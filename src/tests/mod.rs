#[cfg(all(feature = "3d", feature = "default-collider"))]
use crate::math::Real;
use crate::prelude::*;
#[cfg(all(
    feature = "default-collider",
    any(feature = "parry-f32", feature = "parry-f64")
))]
use approx::assert_relative_eq;
use bevy::{
    ecs::schedule::{LogLevel, ScheduleBuildSettings, ScheduleLabel},
    prelude::*,
    time::TimeUpdateStrategy,
};
use core::time::Duration;

#[cfg(all(feature = "2d", feature = "enhanced-determinism"))]
mod determinism_2d;

fn create_app() -> App {
    let mut app = App::new();

    app.add_plugins((
        MinimalPlugins,
        TransformPlugin,
        PhysicsPlugins::default(),
        bevy::asset::AssetPlugin::default(),
        #[cfg(all(feature = "collider-from-mesh", feature = "default-collider"))]
        bevy::mesh::MeshPlugin,
        #[cfg(feature = "bevy_scene")]
        bevy::scene::ScenePlugin,
    ))
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
        1.0 / 60.0,
    )));

    app.finish();

    app
}

fn tick_app(app: &mut App, timestep: f64) {
    let strategy = TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(timestep));

    if let Some(mut update_strategy) = app.world_mut().get_resource_mut::<TimeUpdateStrategy>() {
        *update_strategy = strategy;
    } else {
        app.insert_resource(strategy);
    }

    app.update();
}

#[cfg(all(feature = "3d", feature = "default-collider"))]
fn setup_cubes_simulation(mut commands: Commands) {
    let mut next_id = 0;
    // copied from "cubes" example
    let floor_size = Vec3::new(80.0, 1.0, 80.0);
    commands.spawn((
        RigidBody::Static,
        Position(RVector::NEG_Y),
        Collider::cuboid(floor_size.x, floor_size.y, floor_size.z),
    ));

    let radius = 1.0;
    let count_x = 4;
    let count_y = 4;
    let count_z = 4;
    for y in 0..count_y {
        for x in 0..count_x {
            for z in 0..count_z {
                let pos = RVector::new(
                    (x as Real - count_x as Real * 0.5) * 2.1 * radius as Real,
                    10.0 * radius as Real * y as Real,
                    (z as Real - count_z as Real * 0.5) * 2.1 * radius as Real,
                );
                commands.spawn((
                    Transform::default(),
                    RigidBody::Dynamic,
                    Position(pos + RVector::Y * 5.0),
                    Collider::cuboid(radius * 2.0, radius * 2.0, radius * 2.0),
                    Id(next_id),
                ));
                next_id += 1;
            }
        }
    }
}

#[test]
fn it_loads_plugin_without_errors() -> Result<(), Box<dyn core::error::Error>> {
    let mut app = create_app();

    for _ in 0..500 {
        tick_app(&mut app, 1.0 / 60.0);
    }

    Ok(())
}

#[test]
#[cfg(all(
    feature = "default-collider",
    any(feature = "parry-f32", feature = "parry-f64")
))]
fn body_with_velocity_moves() {
    let mut app = create_app();

    app.insert_resource(Gravity::ZERO);

    app.add_systems(Startup, |mut commands: Commands| {
        // move right at 1 unit per second
        commands.spawn((
            Transform::default(),
            RigidBody::Dynamic,
            LinearVelocity(Vector::X),
            #[cfg(feature = "2d")]
            MassPropertiesBundle::from_shape(&Circle::new(0.5), 1.0),
            #[cfg(feature = "3d")]
            MassPropertiesBundle::from_shape(&Sphere::new(0.5), 1.0),
        ));
    });

    // Run startup systems
    app.update();

    const UPDATES: usize = 500;

    for _ in 0..UPDATES {
        tick_app(&mut app, 1.0 / 60.0);
    }

    let mut app_query = app.world_mut().query::<(&Transform, &RigidBody)>();

    let (transform, _body) = app_query.single(app.world()).unwrap();

    assert_relative_eq!(transform.translation.y, 0.);
    assert_relative_eq!(transform.translation.z, 0.);

    // make sure we end up in the expected position
    assert_relative_eq!(
        transform.translation.x,
        1. * UPDATES as f32 * 1. / 60.,
        epsilon = 0.03 // allow some leeway, as we might be one frame off
    );
}

#[derive(Component, Clone, Copy, Debug, PartialEq, PartialOrd, Eq, Ord)]
#[cfg(all(feature = "3d", feature = "default-collider"))]
struct Id(usize);

#[cfg(all(feature = "3d", feature = "default-collider"))]
#[test]
fn cubes_simulation_is_locally_deterministic() {
    use itertools::Itertools;

    fn run_cubes() -> Vec<(Id, Transform)> {
        let mut app = create_app();

        app.add_systems(Startup, setup_cubes_simulation);

        // Run startup systems
        app.update();

        const SECONDS: usize = 5;
        const UPDATES: usize = 60 * SECONDS;

        for _ in 0..UPDATES {
            tick_app(&mut app, 1.0 / 60.0);
        }

        let mut app_query = app.world_mut().query::<(&Id, &Transform)>();

        let mut bodies: Vec<(Id, Transform)> = app_query
            .iter(app.world())
            .map(|(id, transform)| (*id, *transform))
            .collect();
        bodies.sort_by_key(|b| b.0);
        bodies
    }

    // run simulation and check that results are equal each time
    for (a, b) in (0..4).map(|_| run_cubes()).tuple_windows() {
        assert_eq!(a, b);
    }
}

#[test]
fn no_ambiguity_errors() {
    #[derive(ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
    struct DeterministicSchedule;

    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        PhysicsPlugins::new(DeterministicSchedule)
            .build()
            .disable::<ColliderHierarchyPlugin>(),
        bevy::asset::AssetPlugin::default(),
        #[cfg(feature = "bevy_scene")]
        bevy::scene::ScenePlugin,
        #[cfg(all(feature = "collider-from-mesh", feature = "default-collider"))]
        bevy::mesh::MeshPlugin,
    ))
    .edit_schedule(DeterministicSchedule, |s| {
        s.set_build_settings(ScheduleBuildSettings {
            ambiguity_detection: LogLevel::Error,
            ..default()
        });
    })
    .add_systems(Update, |w: &mut World| {
        w.run_schedule(DeterministicSchedule);
    })
    .finish();
    app.update();
}

/// emm: a frozen floor stays in the collider tree, so a dynamic body lands on it.
#[cfg(all(feature = "3d", feature = "default-collider"))]
#[test]
fn a_body_lands_on_a_frozen_floor() {
    let mut app = create_app();
    let floor = app
        .world_mut()
        .spawn((
            RigidBody::Static,
            Collider::cuboid(10.0, 1.0, 10.0),
            Transform::from_xyz(0.0, -0.5, 0.0),
        ))
        .id();
    for _ in 0..3 {
        tick_app(&mut app, 1.0 / 60.0);
    }
    app.world_mut().entity_mut(floor).insert(FrozenCollider);
    let ball = app
        .world_mut()
        .spawn((
            RigidBody::Dynamic,
            Collider::sphere(0.5),
            Transform::from_xyz(0.0, 2.0, 0.0),
        ))
        .id();
    for _ in 0..120 {
        tick_app(&mut app, 1.0 / 60.0);
    }
    let y = app.world().get::<Position>(ball).unwrap().y;
    assert!(
        y > 0.4 && y < 0.6,
        "the ball didn't rest on the floor: y = {y}"
    );
}

/// emm: the step's change scans leave a frozen collider out. Each change below breaks the promise
/// `FrozenCollider` makes, so each must go unseen.
#[cfg(all(feature = "3d", feature = "default-collider"))]
#[test]
fn a_frozen_colliders_changes_are_left_out_of_the_step() {
    let mut app = create_app();
    let floor = app
        .world_mut()
        .spawn((
            RigidBody::Static,
            Collider::cuboid(10.0, 1.0, 10.0),
            Transform::from_xyz(0.0, -0.5, 0.0),
        ))
        .id();
    for _ in 0..3 {
        tick_app(&mut app, 1.0 / 60.0);
    }
    app.world_mut().entity_mut(floor).insert(FrozenCollider);
    tick_app(&mut app, 1.0 / 60.0);
    let aabb = *app.world().get::<ColliderAabb>(floor).unwrap();
    let mass = *app.world().get::<ColliderMassProperties>(floor).unwrap();

    app.world_mut().get_mut::<Position>(floor).unwrap().0 = RVector::Y * 5.0;
    tick_app(&mut app, 1.0 / 60.0);
    assert_eq!(
        *app.world().get::<ColliderAabb>(floor).unwrap(),
        aabb,
        "a frozen collider's AABB was updated"
    );

    let mut floor_mut = app.world_mut().entity_mut(floor);
    let mut transform = floor_mut.get_mut::<Transform>().unwrap();
    transform.translation.y = -3.0;
    transform.scale = Vec3::splat(2.0);
    floor_mut.insert(ColliderDensity(5.0));
    tick_app(&mut app, 1.0 / 60.0);
    assert_eq!(
        app.world().get::<Position>(floor).unwrap().0,
        RVector::Y * 5.0,
        "a frozen collider's transform was copied to its position"
    );
    assert_eq!(
        app.world().get::<Collider>(floor).unwrap().scale(),
        Vec3::ONE,
        "a frozen collider was scaled"
    );
    assert_eq!(
        *app.world().get::<ColliderMassProperties>(floor).unwrap(),
        mass,
        "a frozen collider's mass properties were updated"
    );
}

/// emm: the step's other scans leave a frozen collider out too: its rotation isn't copied to its
/// transform, nor its shape or centre of mass to the body's size metrics, nor its mass properties to
/// the body's centre of mass, nor a frozen child collider's new scale to its shape.
#[cfg(all(feature = "3d", feature = "default-collider"))]
#[test]
fn a_frozen_colliders_other_changes_are_left_out_too() {
    let mut app = create_app();
    let floor = app
        .world_mut()
        .spawn((
            RigidBody::Static,
            Collider::cuboid(10.0, 1.0, 10.0),
            Transform::from_xyz(0.0, -0.5, 0.0),
        ))
        .id();
    let body = app
        .world_mut()
        .spawn((RigidBody::Static, Transform::from_xyz(20.0, 0.0, 0.0)))
        .id();
    let child = app
        .world_mut()
        .spawn((
            Collider::cuboid(1.0, 1.0, 1.0),
            Transform::from_xyz(1.0, 0.0, 0.0),
            ChildOf(body),
        ))
        .id();
    for _ in 0..3 {
        tick_app(&mut app, 1.0 / 60.0);
    }
    app.world_mut().entity_mut(floor).insert(FrozenCollider);
    app.world_mut().entity_mut(child).insert(FrozenCollider);
    tick_app(&mut app, 1.0 / 60.0);
    let transform = *app.world().get::<Transform>(floor).unwrap();
    let metrics = *app.world().get::<BodySizeMetrics>(floor).unwrap();
    let center = *app.world().get::<ComputedCenterOfMass>(floor).unwrap();

    app.world_mut().get_mut::<Rotation>(floor).unwrap().0 = Quat::from_rotation_y(1.0);
    tick_app(&mut app, 1.0 / 60.0);
    assert_eq!(
        *app.world().get::<Transform>(floor).unwrap(),
        transform,
        "a frozen collider's rotation was copied to its transform"
    );

    app.world_mut()
        .entity_mut(floor)
        .insert(Collider::sphere(20.0));
    tick_app(&mut app, 1.0 / 60.0);
    assert_eq!(
        *app.world().get::<BodySizeMetrics>(floor).unwrap(),
        metrics,
        "a frozen collider's new shape reached its body's size metrics"
    );

    app.world_mut()
        .get_mut::<ComputedCenterOfMass>(floor)
        .unwrap()
        .0 = Vec3::X * 3.0;
    tick_app(&mut app, 1.0 / 60.0);
    assert_eq!(
        *app.world().get::<BodySizeMetrics>(floor).unwrap(),
        metrics,
        "a frozen body's new centre of mass reached its size metrics"
    );
    app.world_mut()
        .get_mut::<ComputedCenterOfMass>(floor)
        .unwrap()
        .0 = center.0;

    let mut properties = app
        .world_mut()
        .get_mut::<ColliderMassProperties>(floor)
        .unwrap();
    *properties = ColliderMassProperties::from(
        crate::dynamics::rigid_body::mass_properties::MassProperties {
            center_of_mass: Vec3::new(1.0, 2.0, 3.0),
            ..**properties
        },
    );
    tick_app(&mut app, 1.0 / 60.0);
    assert_eq!(
        *app.world().get::<ComputedCenterOfMass>(floor).unwrap(),
        center,
        "a frozen collider's mass properties reached its body's centre of mass"
    );

    app.world_mut().get_mut::<Transform>(body).unwrap().scale = Vec3::splat(2.0);
    tick_app(&mut app, 1.0 / 60.0);
    assert_eq!(
        app.world().get::<Collider>(child).unwrap().scale(),
        Vec3::ONE,
        "a frozen child collider was scaled"
    );
}

/// emm: a frozen collider disabled and enabled again leaves the collider tree and comes back to it
/// where it was, so a body falls through it and then lands on it.
#[cfg(all(feature = "3d", feature = "default-collider"))]
#[test]
fn a_frozen_floor_disabled_and_enabled_again_collides_again() {
    let mut app = create_app();
    let floor = app
        .world_mut()
        .spawn((
            RigidBody::Static,
            Collider::cuboid(10.0, 1.0, 10.0),
            Transform::from_xyz(0.0, -0.5, 0.0),
        ))
        .id();
    for _ in 0..3 {
        tick_app(&mut app, 1.0 / 60.0);
    }
    app.world_mut()
        .entity_mut(floor)
        .insert((FrozenCollider, ColliderDisabled));
    let ball = app
        .world_mut()
        .spawn((
            RigidBody::Dynamic,
            Collider::sphere(0.5),
            Transform::from_xyz(0.0, 2.0, 0.0),
        ))
        .id();
    for _ in 0..60 {
        tick_app(&mut app, 1.0 / 60.0);
    }
    let y = app.world().get::<Position>(ball).unwrap().y;
    assert!(y < -1.0, "the ball rested on a disabled floor: y = {y}");

    app.world_mut()
        .entity_mut(floor)
        .remove::<ColliderDisabled>();
    let mut ball_mut = app.world_mut().entity_mut(ball);
    ball_mut.get_mut::<Position>().unwrap().0 = RVector::Y * 2.0;
    ball_mut.get_mut::<LinearVelocity>().unwrap().0 = RVector::ZERO;
    for _ in 0..120 {
        tick_app(&mut app, 1.0 / 60.0);
    }
    let y = app.world().get::<Position>(ball).unwrap().y;
    assert!(
        y > 0.4 && y < 0.6,
        "the ball didn't rest on the enabled floor: y = {y}"
    );
}
