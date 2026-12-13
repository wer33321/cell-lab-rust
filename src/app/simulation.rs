use cell_lab_rust::sim::{Challenge, DT, World};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum RunMode {
    Rate(f64),
    Maximum,
}

/// Runs the simulation worker at BELOW_NORMAL priority so the UI and render
/// threads keep responsive frame times even when superspeed saturates a core.
#[cfg(windows)]
fn lower_thread_priority() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThread() -> *mut std::ffi::c_void;
        fn SetThreadPriority(thread: *mut std::ffi::c_void, level: i32) -> i32;
    }
    const THREAD_PRIORITY_BELOW_NORMAL: i32 = -1;
    unsafe {
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
    }
}

#[cfg(not(windows))]
fn lower_thread_priority() {}

pub(super) struct SimulationState {
    pub world: World,
    pub challenge: Option<Challenge>,
    pub challenge_hold: f32,
    pub challenge_won: bool,
    pub mode: RunMode,
    pub epoch: u64,
}

impl SimulationState {
    pub fn advance(&mut self) {
        self.world.step();
        observe_challenge(
            &self.world,
            self.challenge,
            &mut self.challenge_hold,
            &mut self.challenge_won,
        );
    }
}

pub(super) fn observe_challenge(
    world: &World,
    challenge: Option<Challenge>,
    hold: &mut f32,
    won: &mut bool,
) -> bool {
    if let Some(challenge) = challenge
        && !*won
    {
        if challenge.satisfied(world) {
            *hold += DT;
            if *hold >= 10.0 {
                *won = true;
                return true;
            }
        } else {
            *hold = 0.0;
        }
    }
    false
}

pub(super) struct SimulationRunner {
    pub shared: Arc<Mutex<SimulationState>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl SimulationRunner {
    pub fn start(shared: Arc<Mutex<SimulationState>>) -> Result<Self, String> {
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = Arc::clone(&stop);
        let worker_state = Arc::clone(&shared);
        let thread = thread::Builder::new()
            .name("cell-lab-simulation".into())
            .spawn(move || {
                lower_thread_priority();
                let mut last = Instant::now();
                let mut epoch = 0;
                let mut accumulator = 0.0_f64;
                while !worker_stop.load(Ordering::Acquire) {
                    let mut state = match worker_state.lock() {
                        Ok(state) => state,
                        Err(error) => {
                            eprintln!("Simulation worker state failed: {error}");
                            break;
                        }
                    };
                    let now = Instant::now();
                    if epoch != state.epoch {
                        accumulator = 0.0;
                        last = now;
                        epoch = state.epoch;
                    }
                    if let RunMode::Rate(rate) = state.mode {
                        accumulator = (accumulator + now.duration_since(last).as_secs_f64() * rate)
                            .min(f64::MAX);
                    }
                    last = now;
                    let deadline = now + Duration::from_millis(3);
                    while !worker_stop.load(Ordering::Acquire) && Instant::now() < deadline {
                        match state.mode {
                            RunMode::Maximum => state.advance(),
                            RunMode::Rate(_) if accumulator >= f64::from(DT) => {
                                state.advance();
                                accumulator -= f64::from(DT);
                            }
                            RunMode::Rate(_) => break,
                        }
                    }
                    let delay = match state.mode {
                        RunMode::Maximum => Duration::ZERO,
                        RunMode::Rate(rate) => Duration::from_secs_f64(
                            ((f64::from(DT) - accumulator).max(0.0) / rate).min(0.01),
                        ),
                    };
                    drop(state);
                    if delay.is_zero() {
                        thread::yield_now();
                    } else {
                        thread::sleep(delay);
                    }
                }
            })
            .map_err(|error| format!("Cannot start simulation worker: {error}"))?;
        Ok(Self {
            shared,
            stop,
            thread: Some(thread),
        })
    }

    pub fn stop(&mut self) -> Result<(), String> {
        self.request_stop();
        if let Some(thread) = self.thread.take() {
            thread.join().map_err(|_| {
                "Simulation worker panicked; the plate has been frozen.".to_string()
            })?;
        }
        Ok(())
    }

    pub fn request_stop(&self) {
        self.stop.store(true, Ordering::Release);
    }
}

impl Drop for SimulationRunner {
    fn drop(&mut self) {
        if let Err(error) = self.stop() {
            eprintln!("{error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cell_lab_rust::sim::{Genome, Substrate};

    #[test]
    fn superspeed_runs_without_render_frames_and_stops_with_live_edits_preserved() {
        let shared = Arc::new(Mutex::new(SimulationState {
            world: World::from_substrate(Substrate {
                nutrient_rate: 0.0,
                ..Substrate::default()
            }),
            challenge: None,
            challenge_hold: 0.0,
            challenge_won: false,
            mode: RunMode::Maximum,
            epoch: 1,
        }));
        let mut runner = SimulationRunner::start(Arc::clone(&shared)).unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let mut state = shared.lock().unwrap();
            if state.world.elapsed >= 2.0 {
                let mut substrate = state.world.substrate.clone();
                substrate.cell_limit = 7;
                substrate
                    .cell_tuning
                    .upkeep
                    .insert(cell_lab_rust::sim::CellKind::Flagellocyte, 0.25);
                substrate.cell_tuning.division_force = 3.0;
                state.world.apply_substrate(substrate).unwrap();
                assert!(state.world.seed(&Genome::preset(0), 0, [0.0; 2]));
                break;
            }
            drop(state);
            assert!(
                Instant::now() < deadline,
                "worker did not advance without UI frames"
            );
            thread::sleep(Duration::from_millis(1));
        }
        runner.stop().unwrap();
        let elapsed = shared.lock().unwrap().world.elapsed;
        thread::sleep(Duration::from_millis(20));
        let state = shared.lock().unwrap();
        assert_eq!(state.world.elapsed, elapsed);
        assert_eq!(state.world.substrate.cell_limit, 7);
        assert_eq!(
            state
                .world
                .substrate
                .cell_tuning
                .upkeep_for(cell_lab_rust::sim::CellKind::Flagellocyte),
            0.25
        );
        assert_eq!(state.world.substrate.cell_tuning.division_force, 3.0);
        assert!(!state.world.cells.is_empty());
    }

    #[test]
    fn worker_challenge_checks_every_step_instead_of_only_display_frames() {
        let mut state = SimulationState {
            world: Challenge::SunlitBloom.world(),
            challenge: Some(Challenge::SunlitBloom),
            challenge_hold: 0.0,
            challenge_won: false,
            mode: RunMode::Maximum,
            epoch: 1,
        };
        state.world.sprinkle(&Genome::preset(0), 0, 55);
        for _ in 0..300 {
            state.advance();
        }
        assert!(!state.challenge_won);
        state.world.cells.clear();
        state.advance();
        assert_eq!(state.challenge_hold, 0.0);
        state.world.sprinkle(&Genome::preset(0), 0, 55);
        for _ in 0..601 {
            state.advance();
        }
        assert!(state.challenge_won);
    }
}
