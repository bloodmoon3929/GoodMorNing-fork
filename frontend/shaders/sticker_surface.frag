#include <flutter/runtime_effect.glsl>

uniform vec2 uSize;
uniform vec2 uLight;
uniform float uStrength;
uniform float uHasNormals;
uniform sampler2D uAlbedo;
uniform sampler2D uNormals;
out vec4 fragColor;

float silhouette(vec2 uv) {
  if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0) return 0.0;
  return texture(uAlbedo, uv).a;
}

vec3 bevelNormal(vec2 uv) {
  // Estimate the rounded lip of older stickers from their cutout.
  float horizontal = silhouette(uv - vec2(0.026, 0.0)) - silhouette(uv + vec2(0.026, 0.0));
  float vertical = silhouette(uv - vec2(0.0, 0.026)) - silhouette(uv + vec2(0.0, 0.026));
  return normalize(vec3(vec2(horizontal, vertical) * 0.72 + (uv - 0.5) * 1.02, 1.0));
}

void main() {
  vec2 uv = FlutterFragCoord().xy / uSize;
  vec4 sampleColor = texture(uAlbedo, uv);
  vec3 normal = uHasNormals > 0.5
      ? normalize(texture(uNormals, uv).rgb * 2.0 - 1.0)
      : bevelNormal(uv);
  vec3 light = normalize(vec3(uLight * 1.48 + vec2(-0.24, -0.42), 0.85));
  vec3 view = vec3(0.0, 0.0, 1.0);
  vec3 halfVector = normalize(light + view);
  float diffuse = max(dot(normal, light), 0.0);
  float reflection = max(dot(normal, halfVector), 0.0);
  float coat = pow(reflection, 72.0) * 0.78 + pow(reflection, 18.0) * 0.16;
  float fresnel = 0.045 + 0.13 * pow(1.0 - clamp(normal.z, 0.0, 1.0), 3.0);
  vec3 color = sampleColor.rgb / max(sampleColor.a, 0.001);
  color *= 0.64 + 0.36 * diffuse;
  float highlight = coat * (0.14 + uStrength * 0.35) + fresnel * diffuse * 0.25;
  color += max(vec3(1.0, 0.98, 0.94) - color, vec3(0.0)) * highlight;
  float shadow = silhouette(uv - vec2(0.012, 0.024)) * (1.0 - sampleColor.a) * 0.33;
  fragColor = vec4(clamp(color, 0.0, 1.0) * sampleColor.a + vec3(0.14, 0.10, 0.08) * shadow,
                   sampleColor.a + shadow);
}
