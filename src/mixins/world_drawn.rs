// The world is drawn (the render library's `world_drawn`): the overlay goes on top. The game's
// draw (bridge.rs) takes the engine's own `WorldDrawn`, the same fields this one has.
fn horizonmatica_world_drawn(world: &mut WorldDrawn<'_>) {
    let mut engine = horizon_client_render::render_slots::WorldDrawn {
        device: world.device,
        queue: world.queue,
        encoder: &mut *world.encoder,
        color: world.color,
        color_view: world.color_view,
        color_format: world.color_format,
        size: world.size,
        depth: world.depth,
        depth_size: world.depth_size,
        view_proj: world.view_proj,
        jittered: world.jittered,
        camera: world.camera,
        entities: world.entities,
        spans: world.spans,
        motion: world.motion,
        atlas: world.atlas,
        quad_indices: world.quad_indices,
        block_sprites: horizon_client_render::render_slots::BlockSpriteArrays {
            views: world.block_sprites.views,
            split: world.block_sprites.split,
            size: world.block_sprites.size,
            nearest: world.block_sprites.nearest,
            filtered: world.block_sprites.filtered,
        },
        look: world.look,
    };
    ::horizonmatica::render::world_drawn(
        &mut engine as *mut horizon_client_render::render_slots::WorldDrawn<'_> as *mut (),
    );
}
