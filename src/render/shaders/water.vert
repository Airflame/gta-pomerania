// The water: the sea's mesh (rings round the camera) moved by its waves, which die down over
// the shallows; lakes and rivers as they are. `waves.glsl` is put in front of it.

attribute vec3 in_position;
attribute vec4 in_color;
attribute vec2 in_uv;
uniform mat4 mvp;
uniform mat4 model;
// xyz: the point that `mvp` takes as the origin (the camera, see `Renderer::set_camera`)
uniform vec4 origin;
// xyz: camera position, w: where the fog ends
uniform vec4 camera;
// x: 0 lakes and rivers, 1 the sea with its waves, 2 the sea without them; y: the depth that
// the water map's full red stands for (m); z: the spacing of the sea mesh's vertices per metre
// from the camera; w: how far below the still surface the bed is drawn where the map has it
// at the surface (m)
uniform vec4 water_kind;
// the water map's texture coordinates are (plan - xy) * zw
uniform vec4 water_map_transform;
uniform sampler2D water_map;
varying highp vec3 v_world;
varying highp vec2 v_plan;
varying highp float v_lift;

void main() {
    vec4 world = model * vec4(in_position, 1.0);
    vec2 plan = world.xz;
    vec3 displacement = vec3(0.0);
    if (water_kind.x > 0.5 && water_kind.x < 1.5) {
        float depth = texture2DLod(water_map, (plan - water_map_transform.xy) * water_map_transform.zw, 0.0).r * water_kind.y;
        float spacing = water_kind.z * length(plan - camera.xz);
        displacement = wave_displacement(plan, spacing) * shoaling(depth);
    }
    v_plan = plan;
    v_lift = displacement.y;
    v_world = world.xyz + displacement;
    // relative to the camera before the projection (see `scene.vert`)
    gl_Position = mvp * vec4(world.xyz - origin.xyz + displacement, 1.0);
}
