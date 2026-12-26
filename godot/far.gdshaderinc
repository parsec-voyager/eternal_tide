// The Earth's tiles past the camera's far plane (ErEarth: earth.rs set_far()). The view reaches as far as the ground can
// be seen, whatever the drone's size, but the far plane can't: a millionfold of the near one's distance is about as far
// as Godot's culling and the headset's depth buffer go, and a drone a few centimeters tall sees mountains 100 km off.
// So from er_far_depth.x (drawn units, along the view) on, one over the depth written falls evenly with the distance's
// logarithm, not as one over the distance: what's further is still behind what's nearer, told apart as finely all the
// way (to a thousandth of its distance in the headset), and the view's end comes out before the far plane. Only the
// depth: where a point is on the picture, and all that's worked out from how far it is, stays.
// er_far_depth: from how far on (past everything: nothing's changed), one over that, and by how much one over the depth
// falls each time the distance doubles.
global uniform vec3 er_far_depth;

// Where a point in the view's space is drawn, by the view's projection
vec4 er_far_position(vec3 at, mat4 projection) {
	vec4 er_p = projection * vec4(at, 1.0);
	if (er_p.w > er_far_depth.x) {
		float er_over = er_far_depth.y - er_far_depth.z * log2(er_p.w * er_far_depth.y);
		// (a projection's depth is -m22 + (m32 + m22 m33) / w, m33 the eye's place along the view)
		er_p.z = er_p.w * ((projection[3][2] + projection[2][2] * projection[3][3]) * er_over - projection[2][2]);
	}
	return er_p;
}
