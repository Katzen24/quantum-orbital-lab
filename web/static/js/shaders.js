const COLOUR = `
uniform vec3 positive;
uniform vec3 negative;
uniform vec3 neutral;
uniform int colourMode;
vec3 fieldColour(vec2 field) {
  if (colourMode == 2) {
    return pow(0.56 + 0.4 * cos(atan(field.y, field.x) + vec3(0.0, -2.0944, 2.0944)), vec3(2.2));
  }
  vec3 target = field.x >= 0.0 ? positive : negative;
  return colourMode == 0 ? target : mix(neutral, target, min(1.0, abs(field.x)));
}`;

export const surfaceVertex = `
attribute vec2 field;
attribute vec3 oldPosition;
attribute vec3 oldNormal;
attribute vec2 oldField;
uniform float blend;
uniform float swing;
uniform float rest;
varying vec2 vField;
varying vec3 vNormal;
varying vec3 vView;
varying vec3 vLocal;
void main() {
  vec3 place = mix(oldPosition, position, blend);
  vec3 facing = mix(oldNormal, normal, blend);
  if (rest > 0.0) {
    vec3 radial = normalize(position);
    place = mix(radial * rest, place, swing);
    facing = mix(radial, facing, swing);
  }
  vField = mix(oldField, field, blend);
  vLocal = place;
  vNormal = normalize(normalMatrix * facing);
  vec4 view = modelViewMatrix * vec4(place, 1.0);
  vView = -view.xyz;
  gl_Position = projectionMatrix * view;
}`;

export const surfaceFragment = `
uniform bool cut;
uniform bool nodes;
varying vec2 vField;
varying vec3 vNormal;
varying vec3 vView;
varying vec3 vLocal;
${COLOUR}
void main() {
  if (cut && vLocal.y < 0.0) discard;
  vec3 facing = normalize(vNormal);
  vec3 eye = isOrthographic ? vec3(0.0, 0.0, 1.0) : normalize(vView);
  bool inside = dot(facing, eye) < 0.0;
  if (inside) facing = -facing;
  vec3 base = fieldColour(vField);
  if (nodes && colourMode != 2) {
    float width = fwidth(vField.x) * 1.2;
    base = mix(vec3(0.02), base, smoothstep(0.0, max(width, 1e-5), abs(vField.x)));
  }
  vec3 key = normalize(vec3(-0.45, 0.65, 0.75));
  vec3 fill = normalize(vec3(0.85, -0.25, 0.4));
  float diffuse = 0.8 * max(dot(facing, key), 0.0) + 0.2 * max(dot(facing, fill), 0.0);
  float sky = 0.5 + 0.5 * facing.y;
  float shine = pow(max(dot(facing, normalize(key + eye)), 0.0), 56.0);
  float rim = pow(1.0 - max(dot(facing, eye), 0.0), 3.0);
  vec3 lit = base * (0.16 + 0.14 * sky + diffuse);
  if (inside) lit *= 0.55;
  else lit += 0.2 * shine + rim * (0.35 * base + vec3(0.03, 0.045, 0.075));
  gl_FragColor = vec4(lit, 1.0);
  #include <colorspace_fragment>
}`;

export const pointsVertex = `
attribute vec2 field;
attribute float subshell;
attribute vec3 oldPosition;
uniform float blend;
uniform float size;
uniform float reach;
uniform bool stretch;
uniform bool grouped;
uniform vec4 groups[19];
varying vec2 vField;
varying vec3 vColour;
varying float vShown;
varying float vDepth;
varying vec3 vLocal;
void main() {
  vec3 place = mix(oldPosition, position, blend);
  if (stretch) {
    float r = max(length(place), 1e-9);
    place *= sqrt(reach / r);
  }
  vField = field;
  vLocal = place;
  vShown = 1.0;
  vColour = vec3(1.0);
  if (grouped) {
    vec4 group = groups[int(subshell + 0.5)];
    vColour = group.rgb;
    vShown = group.a;
  }
  vec4 view = modelViewMatrix * vec4(place, 1.0);
  vDepth = clamp((-view.z / length(cameraPosition) - 0.75) / 0.5, 0.0, 1.0);
  gl_Position = projectionMatrix * view;
  gl_PointSize = vShown < 0.5 ? 0.0 : max(1.0, size / -view.z);
}`;

export const pointsFragment = `
uniform bool cut;
uniform bool grouped;
uniform float opacity;
varying vec2 vField;
varying vec3 vColour;
varying float vShown;
varying float vDepth;
varying vec3 vLocal;
${COLOUR}
void main() {
  if (vShown < 0.5 || (cut && vLocal.y < 0.0)) discard;
  float edge = 2.0 * length(gl_PointCoord - 0.5);
  if (edge > 1.0) discard;
  vec3 colour = grouped ? vColour : fieldColour(vField);
  float heart = 1.0 - smoothstep(0.0, 0.55, edge);
  colour = colour * mix(1.3, 0.6, vDepth) + 0.12 * heart;
  gl_FragColor = vec4(colour, opacity * (1.0 - smoothstep(0.45, 1.0, edge)));
  #include <colorspace_fragment>
}`;
