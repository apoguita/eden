//! Navmesh queries over the `Path` chunk: point location, the
//! A* path search with its funnel, and the path-aware range the world model
//! needs.
//!
//! Path search is exact-required: a path computed differently from the game's is
//! a position the server corrects with a visible snap. The fixtures run as
//! `tests/fixtures.rs`.
//!
//! The public queries are point location
//! ([`find_trapezoid`], [`trapezoid_near`], [`find_trapezoid_snapped`],
//! [`dist_to_trapezoid_sq`]), the search ([`find_path`]), the range
//! ([`path_calc_range`], [`PathDistance`]), the walk ([`path_along`],
//! [`direction_walk`]), the map-level requests ([`path_to_point`],
//! [`path_walkable`]) and the obstacle tests ([`obstacle_at`], [`obstacle_ray`],
//! [`find_path_obstacle`]).
//!
//! Walk-and-slide's fixtures run as `tests/walking.rs`.
//!
//! The static map ([`PathMap`]) and the server's live blocking
//! ([`BlockedPlanes`]) are separate values, handed to every query side by
//! side (`eden_assets::map::path`: *"must not bake the two together at
//! load"*). The map out of its container bytes and the blocking the props'
//! states leave are [`navmesh`] and [`blocked`].
//!
//! [`milepath`] is GWToolbox's visibility-graph planner over this navmesh, for
//! the quest path and multi-map routes: a mod, not the game's own behaviour.
//!
//! # Fidelity
//!
//! The queries reproduce the game's behaviour — comparisons (including which
//! way a tie and a NaN go) and constants — with `OpenTyria`'s `GmPaths.c` as the
//! map of the structure. Where the two differ, the game is followed and a test
//! pins the difference.
//!
//! **Precision.** The code is `f32` per operation throughout, with the table
//! square root / inverse / inverse square root where the game uses them.
//!
//! Not here: the buffered walkable test (not known), the path adjust (the
//! caller keeps [`BlockedPlanes`]), and moving the local player along a path.
//!
//! **Not pinned by a fixture:** the slide's side-crossing cell pick (form A / B
//! by `YB`), the barrier cycle's tie sides, the `1e-4` barrier-length threshold,
//! and the 21-call next-barrier limit.
//!
//! A map whose portal pairing is ambiguous — a pairing key inserted twice, or
//! a partner already paired — is refused ([`PathMapError`]); retail has
//! neither.
//!
//! # Bounds on untrusted input
//!
//! The input is a parsed chunk, so: **minimum input** — a chunk with no
//! planes; every query on it answers "no path". **Maximum allocation** —
//! [`PathMap`] adds one `u32` per plane and 8 bytes per portal to the parsed
//! chunk; a query holds at most [`SEARCH_HEAP_CAP`] queue slots (8 bytes
//! each, 2 MiB), one 48-byte node per trapezoid touched (at most the map's
//! count) and a 4-byte node index per trapezoid of the map, a point-location stack of at most [`LOCATE_ITERATIONS`] + 1
//! entries and a visited set of at most [`LOCATE_ITERATIONS`], and at most
//! [`WAYPOINT_CAP`] waypoints and [`FUNNEL_LOOPS`] steps; a walk holds at most
//! `min(max, WAYPOINT_CAP)` points and runs at most [`WALK_CAP`] crossings,
//! slide advances and rounds each, [`NEXT_BARRIER_CALLS`] barrier steps per
//! barrier, and [`WALK_WORK_CAP`] barrier steps in all. **Invalid input** —
//! a non-finite start or destination of [`find_path`], or start of
//! [`direction_walk`] / [`path_along`], a plane that does not exist,
//! a point in no trapezoid, an unpaired or blocked portal, a chain the funnel
//! cannot follow: each is a [`NoPath`], an empty walk or a shorter path,
//! never a panic; every index was range-checked by the parser and every
//! lookup here is checked again. The non-finite guards are Eden's; point
//! location itself routes a NaN by [`locate`]'s table, so [`find_trapezoid`]
//! and its siblings can answer a real cell for a NaN point.
//!
//! Source: structure from `OpenTyria` `code/GmPaths.c`, `GmPathHeap.c`, `GmPaths.h` (Unlicense,
//! public domain).

pub mod api;
pub mod blocked;
pub mod funnel;
mod heap;
pub mod locate;
pub mod map;
pub mod milepath;
pub mod navmesh;
pub mod obstacle;
mod point;
pub mod range;
pub mod search;
mod slide;
pub mod walk;

/// The synthetic-navmesh and map-container builders (`rect`, `plane`, `map`,
/// `container`): this crate's tests and, through the `test-support` feature,
/// the world's tests build their maps with them (one copy).
#[cfg(any(test, feature = "test-support"))]
#[doc(hidden)]
pub mod testing;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod retail;

/// The chunk a [`PathMap`] is built from and the walk's direction type, so a
/// caller holding only this crate (the `path_query` fuzz target) can parse a
/// map and ask a walk.
pub use eden_assets::map::PathChunk;
/// A plane as [`PathMap::plane`] gives it.
pub use eden_assets::map::path::Plane;
pub use eden_math::Vec2;

pub use api::{OBSTACLE_CELL, obstacle_at, path_to_point, path_walkable};
pub use funnel::{FUNNEL_LOOPS, WAYPOINT_CAP};
pub use locate::{
    BUFFER_REACH_SQ, BUFFER_SLACK, LOCATE_ITERATIONS, SNAP_INSET, SNAP_MIN_WIDTH,
    dist_to_trapezoid_sq, find_trapezoid, find_trapezoid_snapped, point_in_trapezoid,
    trapezoid_near,
};
pub use map::{PairingStats, PathMap, PathMapError, PortalRef, TrapId};
pub use obstacle::{ObstacleHit, ObstacleRayError, find_path_obstacle, obstacle_ray};
pub use point::MapPoint;
pub use range::{
    PathDistance, PathQuery, RANGE_CAP_MARGIN, RANGE_MAX_WAYPOINTS, RANGE_SEARCH_SLACK,
    RANGE_STRAIGHT_SQ, StraightLine, path_calc_range,
};
pub use search::{
    BlockedPlanes, MAX_COST, NoPath, PORTAL_FLAG_SKIP, PathOutcome, SEARCH_EXPANSION_CAP,
    SEARCH_HEAP_CAP, SearchLimits, Waypoint, find_path,
};
pub use walk::{
    DIRECTION_SLACK, MAP_RECT_MARGIN, NEXT_BARRIER_CALLS, SAME_POINT_SQ, WALK_CAP, WALK_WORK_CAP,
    WalkMode, direction_walk, path_along,
};
