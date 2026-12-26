import { engine } from "./engine";

export const LOOKS = ["Natural", "Glow", "CRT", "Ink", "Blueprint", "Raw"] as const;
export const VIEWS = ["None", "Heat", "Acidity", "Air"] as const;

const VERT = `#version 300 es
in vec2 p; out vec2 uv;
void main(){ uv = p*.5+.5; gl_Position = vec4(p,0,1); }`;

// Light is spread a little every frame over a quarter-size grid. Each square
// dims or tints what passes through, so walls cast shadows and dyed water
// colours the light behind it.
const LIGHT = `#version 300 es
precision highp float;
uniform sampler2D color, data, prev; uniform vec2 size; uniform float reach, calm;
in vec2 uv; out vec4 o;
void main(){
  ivec2 q = ivec2(gl_FragCoord.xy), n = textureSize(prev,0);
  vec3 emit = vec3(0), pass = vec3(0);
  for(int i=0;i<4;i++){
    ivec2 c = clamp(q*4 + ivec2(1+2*(i&1), 1+2*(i>>1)) - 1, ivec2(0), ivec2(size)-1);
    vec4 a = texelFetch(color,c,0); float g = texelFetch(data,c,0).a;
    int k = int(a.a*255.+.5)/32;
    emit += a.rgb*a.rgb*g*g;
    pass += k==0||k==5 ? vec3(1) : k==4 ? vec3(.965) : k==2 ? .86+.13*a.rgb : k==6 ? .9+.1*a.rgb : vec3(.62);
  }
  emit*=.25; pass*=.25;
  vec3 s = vec3(0); float w = 0.;
  for(int y=-1;y<=1;y++) for(int x=-1;x<=1;x++){
    if(x==0&&y==0) continue;
    float k = (x==0||y==0)?1.:.7;
    ivec2 c = q+ivec2(x,y);
    if(all(greaterThanEqual(c,ivec2(0)))&&all(lessThan(c,n))) s += texelFetch(prev,c,0).rgb*k;
    w += k;
  }
  vec3 next = emit*.55 + s/w*pass*reach;
  o = vec4(mix(texelFetch(prev,q,0).rgb, next, calm),1);
}`;

// Bloom is blurred once at quarter size, so the full-size pass stays cheap.
const BLUR = `#version 300 es
precision highp float;
uniform sampler2D light; in vec2 uv; out vec4 o;
void main(){
  vec2 n = vec2(textureSize(light,0)); vec3 B = vec3(0);
  for(int i=0;i<8;i++){ float t=float(i)*.785; B += texture(light,uv+vec2(cos(t),sin(t))*2.2/n).rgb; }
  o = vec4(B/8.,1);
}`;

const FINAL = `#version 300 es
precision highp float;
uniform sampler2D color, data, light, blur, air;
uniform vec2 size; uniform float time, bloom, lamp, grain, viewMix; uniform int look, view; uniform vec4 back;
// Shockwaves: middle, how far each has come, and its strength.
uniform vec4 waves[4];
in vec2 uv; out vec4 o;
ivec2 lim; 
vec4 C(ivec2 c){ return texelFetch(color,clamp(c,ivec2(0),lim),0); }
vec4 D(ivec2 c){ return texelFetch(data,clamp(c,ivec2(0),lim),0); }
int K(vec4 c){ return int(c.a*255.+.5)/32; }
float hash(vec2 p){ p=fract(p*vec2(123.34,456.21)); p+=dot(p,p+45.32); return fract(p.x*p.y); }
bool open(int k){ return k==0||k==4||k==5; }
vec3 ramp(float t){
  vec3 a = mix(vec3(.05,.1,.32),vec3(.12,.42,.78),smoothstep(-120.,0.,t));
  a = mix(a,vec3(.1,.13,.16),smoothstep(0.,20.,t));
  a = mix(a,vec3(.42,.1,.36),smoothstep(35.,160.,t));
  a = mix(a,vec3(.86,.24,.16),smoothstep(160.,520.,t));
  a = mix(a,vec3(1.,.74,.2),smoothstep(520.,1100.,t));
  return mix(a,vec3(1.,.98,.9),smoothstep(1100.,1900.,t));
}
void main(){
  lim = ivec2(size)-1;
  vec2 u = vec2(uv.x,1.-uv.y);
  float vig = 1.;
  if(look==2){
    vec2 q = u*2.-1.; q *= 1.+dot(q.yx*q.yx,vec2(.018,.026)); u = q*.5+.5;
    if(any(lessThan(u,vec2(0)))||any(greaterThan(u,vec2(1)))){ o=vec4(0,0,0,1); return; }
    vig = 1.-.35*dot(q*.75,q*.75)*.6;
  }
  vec2 g = u*size; float crest = 0.;
  for(int i=0;i<4;i++) if(waves[i].w>0.){
    vec2 q = g-waves[i].xy; float n = length(q), s = (n-waves[i].z)/(3.+waves[i].z*.07), p = exp(-s*s)*waves[i].w;
    g -= q/max(n,1.)*p*3.; crest += p;
  }
  g = clamp(g,vec2(0),size-.01); ivec2 c = ivec2(g); vec2 f = fract(g);
  vec4 a = C(c), d = D(c); int k = K(a);
  vec3 rgb = a.rgb; float glow = d.a;
  vec4 up = C(c-ivec2(0,1)), dn = C(c+ivec2(0,1)), lf = C(c-ivec2(1,0)), rt = C(c+ivec2(1,0));
  int ku=K(up), kd=K(dn), kl=K(lf), kr=K(rt);
  bool solidish = !open(k), own = back.a>0.;
  float thin = k==4 ? mod(floor(a.a*255.+.5),32.)/31. : 0.;
  if(look==5){ vec3 sky = own ? back.rgb : vec3(.055,.067,.086); rgb = k==0 ? sky : mix(rgb,sky,thin); }
  else if(look==3){
    vec3 paper = (own ? back.rgb : vec3(.93,.905,.85)) - .035*hash(floor(g*2.)*.37);
    float l = dot(rgb,vec3(.3,.59,.11));
    bool edge = solidish && (open(ku)||open(kd)||open(kl)||open(kr));
    float hatch = step(.55, fract((g.x+g.y)*.25)) * step(l,.55) + step(.6, fract((g.x-g.y)*.25)) * step(l,.3);
    rgb = paper;
    if(solidish) rgb = mix(paper*mix(vec3(1),a.rgb*1.25,.55), vec3(.13,.13,.17), .38*min(hatch,1.));
    if(k==4) rgb = mix(paper,vec3(.45),.28);
    if(k==5||glow>.4) rgb = mix(rgb, vec3(.86,.22,.1), .8);
    // Too small for outlines, so creatures are washed in instead.
    if(k==7) rgb = mix(paper*mix(vec3(1),a.rgb*1.15,.85),vec3(.1,.1,.14),.12); else if(edge) rgb = vec3(.1,.1,.14);
  } else if(look==4){
    vec3 blue = own ? back.rgb : vec3(.045,.2,.45);
    float line = max(step(fract(g.x/16.),.06),step(fract(g.y/16.),.06));
    rgb = blue + .05*line;
    bool edge = solidish && (K(up)!=k||K(dn)!=k||K(lf)!=k||K(rt)!=k||distance(a.rgb,rt.rgb)>.32||distance(a.rgb,dn.rgb)>.32);
    if(solidish) rgb = mix(blue,vec3(.35,.6,.9),.12+.3*dot(a.rgb,vec3(.33)));
    if(k==2) rgb += .07*step(.5,fract(g.y*.25+.25*sin(g.x*.3)));
    if(k==4) rgb = mix(rgb,vec3(.6,.8,1.),.2);
    if(k==7) rgb = mix(blue,vec3(.9,.96,1.),.45+.55*dot(a.rgb,vec3(.33))); else if(edge) rgb = vec3(.86,.94,1.);
    if(k==5||glow>.4) rgb = vec3(1.,.8,.45);
  } else {
    vec3 L = texture(light, (g/4.)/vec2(textureSize(light,0))).rgb;
    L = L/(1.+1.6*max(L.r,max(L.g,L.b)));
    float day = look==1 ? .3 : .94;
    vec3 sky = mix(vec3(.052,.066,.088),vec3(.085,.088,.1),u.y)*(look==1?.55:1.);
    if(own) sky = back.rgb;
    if(k==0){ rgb = sky; }
    else if(k==4){
      float n = 0.; vec3 s = vec3(0);
      for(int y=-1;y<=1;y++) for(int x=-1;x<=1;x++){ vec4 q=C(c+ivec2(x,y)); if(K(q)==4){ float m=1.-mod(floor(q.a*255.+.5),32.)/31.; n+=m; s+=q.rgb*m; } }
      rgb = mix(sky, s/max(n,.01), .16+.62*n/9.);
    } else {
      rgb = mix(rgb, (up.a==a.a&&dn.a==a.a&&lf.a==a.a&&rt.a==a.a) ? (up.rgb+dn.rgb+lf.rgb+rt.rgb)*.25 : rgb, k==2?.7:.0);
      if(k==1) rgb *= 1.+grain*(hash(vec2(c))-.5)*.14;
      if(k==1||k==3){ if(open(ku)) rgb*=1.16; if(open(kd)&&c.y<lim.y) rgb*=.78; }
      if(k==2){
        rgb *= .97+.06*sin(g.x*.21+time*1.3+sin(g.y*.17-time)*2.);
        if(open(ku)&&glow<.3) rgb = mix(rgb,vec3(.86,.95,1.),.34);
      }
      if(k==6){
        rgb = mix(sky*1.4, rgb, .66);
        float streak = smoothstep(.86,1.,sin((g.x+g.y)*.33)*.5+.5);
        rgb += .1*streak; if(open(ku)||open(kl)) rgb += .18;
      }
    }
    vec3 lit = rgb*(day + L*lamp*4.5*(look==1?1.6:.7));
    if(k==0) lit += L*lamp*(look==1?.62:.34);
    rgb = mix(lit, a.rgb*1.08, k==0?0.:glow);
    vec3 B = texture(blur, (g/4.)/vec2(textureSize(blur,0))).rgb; B = B/(1.+2.5*max(B.r,max(B.g,B.b)));
    rgb += B*bloom*(look==1?.9:.45);
    rgb = rgb/(1.+max(rgb-.82,0.)*.55);
    // A chosen background shows exactly as picked, plus any light on it.
    if(k==0&&own) rgb = min(sky + L*lamp*(look==1?.62:.34) + B*bloom*(look==1?.9:.45), 1.);
  }
  if(view>0){
    vec3 v = vec3(.09);
    float t = (floor(d.r*255.+.5)*256.+floor(d.g*255.+.5))/16.-273.;
    if(view==1) v = ramp(t);
    if(view==2){
      float ph = (d.b*255.-128.)/127.;
      vec3 z = vec3(.24,.62,.3);
      v = d.b>0. ? (ph<0. ? mix(z,mix(vec3(.95,.8,.2),vec3(.9,.16,.14),smoothstep(.3,1.,-ph)),smoothstep(0.,.35,-ph)) : mix(z,mix(vec3(.2,.45,.85),vec3(.45,.2,.7),smoothstep(.3,1.,ph)),smoothstep(0.,.35,ph))) : vec3(dot(a.rgb,vec3(.33))*.35);
    }
    if(view==3){
      float x = texture(air,((vec2(c)+1.5)/4.)/vec2(textureSize(air,0))).r;
      v = open(k) ? mix(vec3(.62,.1,.12),vec3(.16,.5,.62),smoothstep(.05,1.,x)) : vec3(dot(a.rgb,vec3(.33))*.35);
    }
    rgb = mix(rgb,v,viewMix);
  }
  if(look==2){
    // Scanlines at least 3.5 screen pixels apart, or they blur into wide bands.
    float apart = ceil(3.5*fwidth(uv.y)*size.y);
    rgb *= .8+.3*sin(g.y/apart*6.283);
    rgb *= 1.+.12*vec3(sin(gl_FragCoord.x*2.094),sin(gl_FragCoord.x*2.094+2.09),sin(gl_FragCoord.x*2.094+4.19));
    rgb *= vig*1.15;
  }
  rgb += crest*.09*(1.-rgb);
  o = vec4(rgb,1);
}`;

export interface ViewOptions { look: number; view: number; viewMix: number; bloom: number; light: number; grain: number; calm: boolean; sky: string }

export class Renderer {
  private gl: WebGL2RenderingContext;
  private light: WebGLProgram;
  private final: WebGLProgram;
  private blur: WebGLProgram;
  private spots = new Map<WebGLProgram, Record<string, WebGLUniformLocation | null>>();
  private tex: Record<"color" | "data" | "air", WebGLTexture>;
  private lamps: { tex: WebGLTexture; fb: WebGLFramebuffer }[] = [];
  private lampSize = [1, 1];
  private w = 0;
  private h = 0;

  constructor(private canvas: HTMLCanvasElement) {
    const gl = canvas.getContext("webgl2", { alpha: false, antialias: false, powerPreference: "high-performance" });
    if (!gl) throw new Error("This computer's graphics driver doesn't support WebGL 2.");
    this.gl = gl;
    gl.getExtension("EXT_color_buffer_float");
    gl.getExtension("OES_texture_float_linear");
    this.light = this.program(LIGHT);
    this.final = this.program(FINAL);
    this.blur = this.program(BLUR);
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
    this.tex = { color: this.texture(gl.NEAREST), data: this.texture(gl.NEAREST), air: this.texture(gl.LINEAR) };
  }

  private program(frag: string) {
    const gl = this.gl, p = gl.createProgram()!;
    for (const [type, src] of [[gl.VERTEX_SHADER, VERT], [gl.FRAGMENT_SHADER, frag]] as const) {
      const s = gl.createShader(type)!;
      gl.shaderSource(s, src);
      gl.compileShader(s);
      if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(s) ?? "shader");
      gl.attachShader(p, s);
    }
    gl.bindAttribLocation(p, 0, "p");
    gl.linkProgram(p);
    return p;
  }

  private texture(filter: number) {
    const gl = this.gl, t = gl.createTexture()!;
    gl.bindTexture(gl.TEXTURE_2D, t);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, filter);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, filter);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    return t;
  }

  private fit(w: number, h: number) {
    if (w === this.w && h === this.h) return false;
    const gl = this.gl;
    this.w = w; this.h = h;
    for (const t of [this.tex.color, this.tex.data]) {
      gl.bindTexture(gl.TEXTURE_2D, t);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, w, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
    }
    for (const l of this.lamps) { gl.deleteTexture(l.tex); gl.deleteFramebuffer(l.fb); }
    this.lampSize = [Math.ceil(w / 4), Math.ceil(h / 4)];
    this.lamps = [0, 1, 2].map(() => {
      const tex = this.texture(gl.LINEAR), fb = gl.createFramebuffer()!;
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA16F, this.lampSize[0]!, this.lampSize[1]!, 0, gl.RGBA, gl.HALF_FLOAT, null);
      gl.bindFramebuffer(gl.FRAMEBUFFER, fb);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, tex, 0);
      gl.clear(gl.COLOR_BUFFER_BIT);
      return { tex, fb };
    });
    return true;
  }

  private at(p: WebGLProgram, name: string) {
    let known = this.spots.get(p);
    if (!known) this.spots.set(p, (known = {}));
    return (known[name] ??= this.gl.getUniformLocation(p, name));
  }

  private bind(p: WebGLProgram, list: [string, WebGLTexture][], nums: Record<string, number>) {
    const gl = this.gl;
    gl.useProgram(p);
    list.forEach(([name, t], i) => {
      gl.activeTexture(gl.TEXTURE0 + i);
      gl.bindTexture(gl.TEXTURE_2D, t);
      gl.uniform1i(this.at(p, name), i);
    });
    gl.activeTexture(gl.TEXTURE0);
    gl.uniform2f(this.at(p, "size"), this.w, this.h);
    for (const k in nums) gl.uniform1f(this.at(p, k), nums[k]!);
  }

  /** x, y, radius and strength of each shockwave on screen. */
  waves = new Float32Array(16);

  frame(o: ViewOptions, time: number, all: boolean) {
    const gl = this.gl, w = engine.width, h = engine.height;
    const fresh = this.fit(w, h);
    const rows = engine.draw(all || fresh);
    if (rows) {
      const [a, b] = rows, n = b - a, from = a * w * 4, to = b * w * 4;
      for (const [t, src] of [[this.tex.color, engine.color()], [this.tex.data, engine.data()]] as const) {
        gl.bindTexture(gl.TEXTURE_2D, t);
        gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, a, w, n, gl.RGBA, gl.UNSIGNED_BYTE, src.subarray(from, to));
      }
    }
    if (o.view === 3) {
      const air = engine.air(), px = Uint8Array.from(air.data, (v) => Math.max(0, Math.min(255, v * 255)));
      gl.bindTexture(gl.TEXTURE_2D, this.tex.air);
      gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.R8, air.w, air.h, 0, gl.RED, gl.UNSIGNED_BYTE, px);
      gl.pixelStorei(gl.UNPACK_ALIGNMENT, 4);
    }
    if (o.look <= 2) {
      gl.viewport(0, 0, this.lampSize[0]!, this.lampSize[1]!);
      for (let i = 0; i < 8; i++) {
        const src = this.lamps[0]!, dst = this.lamps[1]!;
        gl.bindFramebuffer(gl.FRAMEBUFFER, dst.fb);
        this.bind(this.light, [["color", this.tex.color], ["data", this.tex.data], ["prev", src.tex]], { reach: o.look === 1 ? 0.994 : 0.985, calm: o.calm ? 0.06 : 0.9 });
        gl.drawArrays(gl.TRIANGLES, 0, 3);
        this.lamps[0] = dst;
        this.lamps[1] = src;
      }
      gl.bindFramebuffer(gl.FRAMEBUFFER, this.lamps[2]!.fb);
      this.bind(this.blur, [["light", this.lamps[0]!.tex]], {});
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    }
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.viewport(0, 0, this.canvas.width, this.canvas.height);
    this.bind(this.final, [["color", this.tex.color], ["data", this.tex.data], ["light", this.lamps[0]!.tex], ["blur", this.lamps[2]!.tex], ["air", this.tex.air]],
      { time, bloom: o.bloom, lamp: o.light, grain: o.grain, viewMix: o.viewMix });
    gl.uniform1i(this.at(this.final, "look"), o.look);
    gl.uniform1i(this.at(this.final, "view"), o.view);
    gl.uniform4fv(this.at(this.final, "waves"), this.waves);
    const sky = parseInt(o.sky.slice(1), 16) || 0;
    gl.uniform4f(this.at(this.final, "back"), (sky >> 16) / 255, (sky >> 8 & 255) / 255, (sky & 255) / 255, o.sky ? 1 : 0);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  }
}
