use bevy::{
    color::palettes::css::*,
    math::bounding::{Aabb2d, BoundingVolume, IntersectsVolume},
    prelude::*,
};

use crate::{
    audio::{
        sfx_trigger::SfxTrigger,
        PlaySound,
    },
    GameState,
    gameplay::{
        player::{
            events::PlayerLand,
            Frog,
            frog_tongue_active,
        },
        spatial_hash_grid::{
            CELL_SIZE,
            SpatialHashGrid,
        },
    },
};

pub struct PhysicsPlugin;

impl Plugin for PhysicsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(FixedUpdate,
            (
                apply_gravity
                    .run_if(in_state(GameState::Game)),
                apply_tongue_forces
                    .run_if(in_state(GameState::Game))
                    .run_if(frog_tongue_active),
                check_collisions
                    .run_if(in_state(GameState::Game)),
                apply_force
                    .run_if(in_state(GameState::Game)),
                apply_velocity
                    .run_if(in_state(GameState::Game)),
                //_debug_gizmos,
            ).chain(),
        );
    }
}

#[derive(Debug, Component)]
pub struct Rigidbody {
    pub mass: f32,
    pub size: Vec2,

    pub solid: bool, // This is to reuse the collision system for entering trigger zones
    pub moveable: bool,
    pub velocity: Vec2,
    pub force: Vec2,
}

impl Default for Rigidbody {
    fn default() -> Self {
        Self {
            mass: 1.0,
            size: Vec2::new(16.0, 16.0),
            
            solid: true,
            moveable: true,
            velocity: Vec2::ZERO,
            force: Vec2::ZERO,
        }
    }
}

fn apply_force(
    time: Res<Time>,
    mut query: Query<&mut Rigidbody>,
) {
    let delta = time.delta_secs();

    for mut rb in &mut query {
        if !rb.moveable {
            continue;
        }

        if rb.mass <= 0.0 {
            continue;
        }

        let acceleration = rb.force / rb.mass;
        
        rb.velocity += acceleration * delta;
        rb.velocity *= 0.99; // Prevent infinite speed
        rb.force = Vec2::ZERO;
    }
}

fn apply_velocity(
    time: Res<Time>,
    mut query: Query<(&mut Transform, &Rigidbody)>,
) {
    let delta = time.delta_secs();

    for (mut transform, rb) in &mut query {
        if !rb.moveable {
            continue;
        }

        transform.translation += (rb.velocity * delta).extend(0.0);
    }
}

fn apply_gravity(mut query: Query<&mut Rigidbody>) {
    for mut rb in &mut query {
        if !rb.moveable {
            continue;
        }

        rb.force += Vec2::new(0.0, -100.0);
    }
}

fn apply_tongue_forces(
    mut query: Query<(&mut Rigidbody, &mut Transform, &Frog)>,
) {
    for (mut rb, mut transform, frog) in &mut query {
        if !rb.moveable {
            continue;
        }

        let current_pos = transform.translation.truncate();
        let offset = current_pos - frog.tongue_pos;
        let current_dist = offset.length();

        if current_dist < frog.tongue_len {
            continue;
        }

        let dir = offset.normalize_or_zero();

        let radial_force = rb.force.dot(dir);
        if radial_force > 0.0 {
            rb.force -= dir * radial_force;
        }

        let radial_velocity = rb.velocity.dot(dir);
        if radial_velocity > 0.0 {
            rb.velocity -= dir * radial_velocity;
        }

        let clamped_pos = frog.tongue_pos + dir * frog.tongue_len;
        transform.translation.x = clamped_pos.x;
        transform.translation.y = clamped_pos.y;
    }
}

// TODO refactor this function to reduce repetition between a and b
fn check_collisions(
    grid: Res<SpatialHashGrid>,
    mut query: Query<(Entity, &mut Transform, &mut Rigidbody)>,
    mut frogs: Query<&mut Frog>,
    mut sfx_triggers: Query<&mut SfxTrigger>,
    mut commands: Commands,
) {
    let moveable_entities: Vec<(Entity, Vec2, Vec2)> = query
        .iter()
        .filter_map(|(ent, t, rb)| {
            if rb.moveable {
                Some((ent, t.translation.truncate(), rb.size))
            } else {
                None
            }
        })
        .collect();

    for (ent_a, pos_a, size_a) in moveable_entities {
        let entities_in_range = grid.get_entities_in_range(
            pos_a,
            size_a,
            CELL_SIZE / 4.0,
        );

        for ent_b in entities_in_range {
            if ent_a == ent_b {
                continue;
            }
        
            if let Ok([(ent_a, mut t_a, mut rb_a), (ent_b, mut t_b, mut rb_b)]) = query.get_many_mut([ent_a, ent_b]) {
                if !rb_a.moveable && !rb_b.moveable {
                    continue;
                }
                
                // Avoid double checking pairs of moveable entities
                if rb_a.moveable && rb_b.moveable && ent_a > ent_b {
                    continue;
                }
                
                let aabb_a = Aabb2d::new(t_a.translation.truncate(), rb_a.size / 2.0);
                let aabb_b = Aabb2d::new(t_b.translation.truncate(), rb_b.size / 2.0);

                if aabb_a.intersects(&aabb_b) {
                    let a_hs = aabb_a.half_size();
                    let a_ctr = aabb_a.center();
                    let b_hs = aabb_b.half_size();
                    let b_ctr = aabb_b.center();

                    let overlap_x = (a_hs.x + b_hs.x) - (a_ctr.x - b_ctr.x).abs();
                    let overlap_y = (a_hs.y + b_hs.y) - (a_ctr.y - b_ctr.y).abs();

                    // For the player only count collisions on the Y axis as landing events.
                    let a_landed = overlap_y <= overlap_x
                        && a_ctr.y > b_ctr.y
                        && rb_a.velocity.y <= 0.0
                        && rb_a.force.y <= 0.0;
                    let b_landed = overlap_y <= overlap_x
                        && b_ctr.y > a_ctr.y
                        && rb_b.velocity.y <= 0.0
                        && rb_b.force.y <= 0.0;

                    if overlap_x < overlap_y {
                        let sign = if a_ctr.x < b_ctr.x { -1.0 } else { 1.0 };
                        let push = Vec3::new(overlap_x * sign, 0.0, 0.0);

                        // Account for non-solid objects (like SFX triggers) that should not push other objects
                        if rb_a.solid && rb_b.solid {
                            if rb_a.moveable && !rb_b.moveable {
                                t_a.translation += push;
                                rb_a.velocity.x = 0.0;
                            } else if !rb_a.moveable && rb_b.moveable {
                                t_b.translation -= push;
                                rb_b.velocity.x = 0.0;
                            } else {
                                t_a.translation += push * 0.5;
                                t_b.translation -= push * 0.5;
                                rb_a.velocity.x = 0.0;
                                rb_b.velocity.x = 0.0;
                            }
                        }

                    } else {
                        let sign = if a_ctr.y < b_ctr.y { -1.0 } else { 1.0 };
                        let push = Vec3::new(0.0, overlap_y * sign, 0.0);
                        
                        if rb_a.solid && rb_b.solid {
                            if rb_a.moveable && !rb_b.moveable {
                                t_a.translation += push;
                                rb_a.velocity.y = 0.0
                            } else if !rb_a.moveable && rb_b.moveable {
                                t_b.translation -= push;
                                rb_b.velocity.y = 0.0;
                            } else {
                                t_a.translation += push * 0.5;
                                t_b.translation -= push * 0.5;
                                rb_a.velocity.y = 0.0;
                                rb_b.velocity.y = 0.0;
                            }
                        }
                    }

                    if a_landed {
                        if let Ok(mut frog) = frogs.get_mut(ent_a) {
                            if !frog.grounded {
                                frog.grounded = true;
                                commands.trigger(PlayerLand);
                            }
                        }
                    }
                    if b_landed {
                        if let Ok(mut frog) = frogs.get_mut(ent_b) {
                            if !frog.grounded {
                                frog.grounded = true;
                                commands.trigger(PlayerLand);
                            }
                        }
                    }

                    // SFX triggers
                    // TODO maybe refactor this to not nest so many if statements... Can't think of a more readable way to do it and its fine for now...
                    if rb_a.solid && !rb_b.solid {
                        if let Ok(_frog) = frogs.get(ent_a) {
                            if let Ok(mut sfx_trigger) = sfx_triggers.get_mut(ent_b) {
                                if !sfx_trigger.triggered {
                                    commands.trigger(PlaySound { name: sfx_trigger.sfx.clone() });
                                    sfx_trigger.triggered = true;
                                }
                            }
                        }
                    }
                    if rb_b.solid && !rb_a.solid {
                        if let Ok(_frog) = frogs.get(ent_b) {
                            if let Ok(mut sfx_trigger) = sfx_triggers.get_mut(ent_a) {
                                if !sfx_trigger.triggered {
                                    commands.trigger(PlaySound { name: sfx_trigger.sfx.clone() });
                                    sfx_trigger.triggered = true;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn _debug_gizmos(
    mut gizmos: Gizmos,
    query: Query<(&Transform, &Rigidbody)>
) {

    for (transform, rb) in query {
        // Draw collider
        if rb.moveable {
            gizmos.rect_2d(transform.translation.truncate(), rb.size, PINK);
        } else {
            gizmos.rect_2d(transform.translation.truncate(), rb.size, RED);
        }

        // Draw velocity
        gizmos.arrow_2d(
            transform.translation.truncate(),
            transform.translation.truncate() + rb.velocity * 5.0,
            BLUE,
        );
    }
}