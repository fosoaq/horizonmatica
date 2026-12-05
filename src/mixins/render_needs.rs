// The overlay hides behind terrain by the world's depth: keep it for `world_drawn`.
fn horizonmatica_render_needs(needs: &mut RenderNeeds) {
    needs.world_depth = true;
}
