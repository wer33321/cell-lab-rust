"""US-006: canonical -> backend vocabulary bridge (AC 3).

Canonical names (schema.py) are the Rust field names. Each backend gets its
own translation, including value-scale conversions where the two
implementations use different units (documented in ../DIFFERENCES.md).

Value scales are canonicalized on the RUST side (the physical values the
Rust sim stores). Conversions to the ORIGINAL slider laws:

  nutrient_lumpiness  canonical 0..1     -> original e.p = frac*100  (x100)
  nutrient_lump_size  canonical int 1..  -> original e.q = frac*0.19+0.01 (linear approx)
  density_gradient    canonical 0..1     -> original e.j = -2*frac  (sign flip, x2)
  (all others)        canonical == original value (same physical law)
"""
from __future__ import annotations

# canonical -> original us004-runner slider key
CANONICAL_TO_ORIGINAL_SLIDER = {
    "radiation": "radiation",
    "viscosity": "viscosity",
    "dynamic_friction": "fricd",
    "static_friction": "frics",
    "nutrient_rate": "food",
    "nutrient_chunk_size": "food_size",
    "nutrient_lumpiness": "food_lump",
    "nutrient_lump_size": "food_lump_size",
    "nutrient_coating": "food_layer",
    "salinity": "salinity",
    "light_amount": "light",
    "light_range": "lightRange",
    "light_rotation": "lightT",
    "gravity": "grav",
    "density": "dens",
    "density_gradient": "grad",
}

# canonical -> original us004-runner checkbox key (nitrates_enabled has no
# original counterpart: the original exposes a nitrates *slider* e.z with
# different semantics; recorded, not silently mapped).
CANONICAL_TO_ORIGINAL_CHECKBOX = {
    "contamination": "add_random",
    "kill_at_edge": "die_edge",
    "point_mutations_only": "tweak",
    "cell_aging": "aging",
    "mobile_food": "mobile_food",
}

# canonical -> rust --test-cli substrate key (identity by design)
CANONICAL_TO_RUST = {
    name: name for name in (
        "radiation", "viscosity", "dynamic_friction", "static_friction",
        "nutrient_rate", "nutrient_chunk_size", "nutrient_lumpiness",
        "nutrient_lump_size", "nutrient_coating", "salinity", "light_amount",
        "light_range", "light_rotation", "gravity", "density",
        "density_gradient", "max_age_hours",
    )
}
CANONICAL_TO_RUST_PLATE = {
    "dish_diameter": "dish_diameter",
    "cell_limit": "cell_limit",
    "food_limit": "food_limit",
    "initial_nitrates": "initial_nitrates",
    "name": "name",
}


def to_original_slider(canonical: str, value: float) -> float:
    """Canonical (rust-scale) value -> original slider value."""
    if canonical == "nutrient_lumpiness":
        return value * 100.0            # e.p = frac*100
    if canonical == "nutrient_lump_size":
        # Rust integer count (1..N) mapped linearly onto the original's
        # continuous law range 0.01..0.20 (approximate — documented).
        n = max(1, int(round(value)))
        return 0.01 + (min(n, 100) - 1) * (0.19 / 99.0)
    if canonical == "density_gradient":
        return -2.0 * value + 0.0       # e.j = -2*frac, descending (no -0.0)
    return value


def to_original_params(parameters: dict[str, float]) -> dict[str, float]:
    """Translate a canonical parameter block to original slider values."""
    return {CANONICAL_TO_ORIGINAL_SLIDER[k]: to_original_slider(k, v)
            for k, v in parameters.items()
            if k in CANONICAL_TO_ORIGINAL_SLIDER}


def to_original_checkboxes(checkboxes: dict[str, bool]) -> dict[str, bool]:
    """Canonical checkbox block -> original runner toggles.

    The original runner's settings engine TOGGLES (a set entry flips the
    checkbox), so the executor must target the desired state, not the
    current one; to_original_checkboxes reports the raw intent and the
    original backend reconciles against observed state.
    """
    return {CANONICAL_TO_ORIGINAL_CHECKBOX[k]: v
            for k, v in checkboxes.items()
            if k in CANONICAL_TO_ORIGINAL_CHECKBOX}


def to_rust_substrate(parameters: dict[str, float], plate: dict) -> dict:
    """Canonical parameters + plate -> rust --test-cli substrate block.

    max_age_hours may appear in either block; parameters take precedence."""
    substrate: dict = {}
    for key, value in plate.items():
        if key in CANONICAL_TO_RUST_PLATE:
            substrate[CANONICAL_TO_RUST_PLATE[key]] = value
        elif key == "max_age_hours":
            substrate["max_age_hours"] = value
    for key, value in parameters.items():
        if key in CANONICAL_TO_RUST:
            substrate[CANONICAL_TO_RUST[key]] = value
    return substrate


def to_rust_checkboxes(checkboxes: dict[str, bool]) -> dict[str, bool]:
    """Canonical checkbox block -> rust substrate bool keys (identity)."""
    return dict(checkboxes)


def entity_screen_position(orig_center: tuple[int, int], radius_px: float,
                           position: list[float]) -> tuple[int, int]:
    """Dish-normalized (-1..1) entity position -> original screen pixels.

    The original microscope viewport shows the dish as a circle; entity
    spawns land via synthesizer taps (screen coords)."""
    cx, cy = orig_center
    return (int(cx + position[0] * radius_px * 0.9),
            int(cy + position[1] * radius_px * 0.9))


def entity_world_position(dish_radius: float,
                          position: list[float]) -> list[float]:
    """Dish-normalized position -> rust world units (dish_radius scale)."""
    return [float(position[0]) * dish_radius * 0.9,
            float(position[1]) * dish_radius * 0.9]