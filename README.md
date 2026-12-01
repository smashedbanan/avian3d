# avian3d 0.8.0, patched for ExtractMeMaybe

The `avian3d` 0.8.0 package as published on crates.io (upstream
[avianphysics/avian](https://github.com/avianphysics/avian) tag `v0.8.0`, commit `a693f2b7cec0955770fabfa45a8e0fae355c449f`, path `crates/avian3d`; the
package has no `.cargo_vcs_info.json`), with this README added, as the first commit, so that a
`[patch.crates-io]` entry takes its dependencies from crates.io as the published crate does. The
commits after it are the changes, each marked `emm:` in the source. Licensed as upstream: MIT or
Apache-2.0 (`LICENSE-MIT`, `LICENSE-APACHE`).

## Changes

- `FrozenCollider` (in the prelude), a marker that the physics step's change scans leave out
  (`Without<FrozenCollider>`, which skips whole archetypes): `update_moved_collider_aabbs`,
  `transform_to_position`, `position_to_transform`, `update_collider_scale`,
  `update_collider_mass_properties`, `queue_mass_recomputation_on_collider_mass_change`,
  `warn_invalid_mass` and `update_body_size_metrics`. It is a promise that the collider's pose,
  shape, scale and mass stay as they are; it keeps its place in the collider tree and collides as
  before. These scans read the change ticks of every collider each step, and a map in
  ExtractMeMaybe has many still ones (107,000 on Customs): together they were about 1.9 ms of a
  5.8 ms step on Streets of Tarkov. Freezing Customs' still colliders alone (with a scratch
  freezer) gave +4.0 to +7.0% FPS. `a_body_lands_on_a_frozen_floor` and
  `a_frozen_floor_disabled_and_enabled_again_collides_again` check that a frozen collider still
  collides, and leaves and rejoins the tree; `a_frozen_colliders_changes_are_left_out_of_the_step`
  and `a_frozen_colliders_other_changes_are_left_out_too` that each scan skips it (each fails
  with its filter removed), but for `warn_invalid_mass`, which only logs.
  [ExtractMeMaybe#919](https://github.com/smashedbanan/ExtractMeMaybe/issues/919) has the
  measurements.
