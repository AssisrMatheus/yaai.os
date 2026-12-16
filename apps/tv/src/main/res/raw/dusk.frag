#version 300 es
// screen: docs/screens/tv-screensaver.screen.md#data
// Fragment port of apps/native/examples/dusk/dusk.wgsl. Evaluate film at
// fixed pixel coordinates instead of retaining a per-pixel storage buffer.
precision highp float;
precision highp int;
uniform float s[40];
uniform vec3 colors[6];
uniform int accentCount;
uniform vec2 size;
out vec4 pixel;

float saturate(float x) { return clamp(x,0.,1.); }

float hash(vec2 p) {
    uvec3 v = uvec3(floatBitsToUint(p),uint(s[0])+1u);
    v = v * 1664530u + 1013904223u;
    v += v.yzx * v.zxy;
    v ^= v >> uvec3(16u);
    v += v.yzx * v.zxy;
    return float(v.x ^ v.y ^ v.z) / 4294967296.;
}

vec3 palette(float t) {
    float u=saturate(t);
    float x=u*float(accentCount-1);
    int i=min(accentCount-2,int(x));
    vec3 accent=mix(colors[i+1],colors[i+2],smoothstep(0.,1.,x-float(i)));
    float warmth=(s[21]-.5)*.86;
    accent*=vec3(1.+warmth,1.,1.-warmth);
    // Keep the centre pure and let the accents emerge towards either end.
    float weight=.48*smoothstep(0.,.5,abs(u-.5));
    return mix(colors[0],accent,weight)*mix(.38,1.32,u);
}

vec2 rotate(vec2 p,float a) {
    return p*cos(a)+vec2(-p.y,p.x)*sin(a);
}

float light(float d,float width) {
    return exp(-abs(d)/width);
}

// Rare diffraction spikes sit above smaller, differently coloured grains.
vec3 stars(vec2 p,float scale,float probability) {
    vec2 cell=floor(p*scale);
    float h=hash(cell);
    if (h>probability) { return vec3(0.); }
    vec2 offset=vec2(hash(cell+17.),hash(cell+93.));
    vec2 q=abs(fract(p*scale)-.22-.56*offset);
    float d=length(q);

    float power=1.-h/probability;
    float core=light(d,.006+.011*power);
    float ray=light(min(q.x,q.y),.002)*light(d,.066);
    return vec3(core*(.35+power), (ray*2.5+light(d,.045))*(.35+power),offset.x);
}

vec3 starlight(vec3 energy) {
    vec3 tint=palette(energy.z);
    float flicker=1.+.02*sin(energy.z*6.283+s[34]*(.8+energy.z));
    return (energy.x*(1.+tint)+energy.y*s[14]*(.7+tint)) * (2.*flicker);
}

// Irregular clusters of dim motes, with a few larger highlights.
// Two incommensurate scales break up the cell pattern. Keep positions fixed per seed.
float motes(vec2 p,float scale,float frequency) {
    vec2 grid=p*scale;
    vec2 cell=floor(grid);
    float h=hash(cell+27.);
    if (h>frequency) {return 0.;}
    vec2 center=.16+.68*vec2(hash(cell+10.),hash(cell+36.));
    vec2 delta=fract(grid)-center;
    float weight=hash(cell+11.);
    float sigma=(.36+.48*weight*weight)*scale/size.y;
    float energy=exp(-dot(delta,delta)/(.5*sigma*sigma));
    return energy*(.12+.82*pow(weight,4.));
}

// Smooth lattice noise over the sky, independent of the pixel grid and film.
float gas(vec2 p) {
    vec2 cell=floor(p);
    vec2 t=fract(p);
    vec2 w=t*t*(3.-2.*t);
    float a=mix(hash(cell),hash(cell+vec2(1.,0.)),w.x);
    float b=mix(hash(cell+vec2(0.,1.)),hash(cell+1.),w.x);
    return 2.*mix(a,b,w.y)-1.;
}

// Separate periodic clocks keep rate edits continuous across the phase wrap.
// Depth scales translation only, so distant gas lags the foreground.
vec2 cameraPoint(vec2 uv,float depth) {
    vec2 position=vec2(.29*sin(2.*s[28]),.16*sin(3.*s[28]));
    float dolly=.78*sin(2.*s[29]);
    float roll=.91*sin(s[30])+.09*sin(3.*s[30]);
    float zoom=exp2(1.-2.*s[5]+s[36]*dolly);
    return rotate(uv,s[36]*roll)*zoom+s[36]*depth*position;
}

// A warped sheet of luminous gas with narrow folds and absorbing dust lanes.
// Sample once per pixel, shared across the three chromatic lens rays.
vec3 nebula(vec2 uv) {
    if (s[37]==0.) {return vec3(0.);}
    vec2 seed=vec2(s[0],12.);
    vec2 drift=vec2(sin(s[32]),cos(s[32]));
    vec2 sky=cameraPoint(uv,.7);
    vec2 center=(vec2(hash(seed+13.),hash(seed+14.))-.5)*vec2(.42,.25);
    vec2 p=(sky-center)*exp2(1.-2.*s[38])*(1.+s[3]*dot(uv,uv));
    float angle=(s[4]-.5)*6.283+(hash(seed+15.)-.5)*1.9;
    vec2 q=rotate(p,angle+s[2]*(2.6+.7*sin(s[26]))*exp(-3.*length(p))+.16*sin(s[27]));
    vec2 base=q*vec2(2.6,3.3)+vec2(23.,14.)+.32*drift;
    vec2 warp=vec2(gas(base),gas(base.yx+37.));
    vec2 v=base+(.18+.58*s[1])*warp+.22*drift.yx;
    float billow=gas(v);
    v+=.24*vec2(billow,gas(v+61.));
    float detail=0.;
    float weight=.54;
    for(int i=0;i<6;i++){
        v=vec2(.8*v.x-.6*v.y,.6*v.x+.8*v.y)*2.12+13.7;
        detail+=weight*gas(v);
        weight*=.64;
    }
    float fold=warp.y*.36+billow*.48+detail*s[39];
    float y=q.y+.11*warp.x+.09*fold;
    float envelope=exp(-1.95*q.x*q.x-9.*y*y);
    float density=smoothstep(-.48,.92,fold+.42*envelope);
    float edge=light(fold-.24,.085+.08*(1.-s[39]));
    float lane=smoothstep(.015,.21,abs(fold+.21));
    vec3 tint=palette(.5+.44*warp.x+.28*billow+.22*q.x);
    vec3 glow=palette(.5+.43*sin(4.*q.x+warp.y+fold));
    vec3 emission=tint*density*(.34+.73*lane)+(.16+glow)*edge*s[39]*.74;
    vec3 halo=s[10]*glow*(.16+.58*density);
    return s[37]*envelope*(emission+halo)*(.24+.76*lane)*(1.08+.12*sin(3.*s[33]));
}

// A rotating field compresses the band near its turning point.
vec3 scene(vec2 uv,vec3 cloud) {
    vec2 seed=vec2(s[0],12.);
    float clock=s[26]; // winding, revolution, pan, zoom, roll, bend, current, light
    float phase=hash(seed)*6.283+.8*sin(2.*s[31]);
    float flow=s[6]*(1.+.23*sin(2.*s[32]));
    float luminosity=1.+.12*sin(3.*s[33]);
    vec2 center=(vec2(hash(seed+1.),hash(seed+2.))-.5)*vec2(.44,.30);
    vec2 camera=cameraPoint(uv,1.);
    vec2 p=(camera-center)*(1.+s[3]*dot(uv,uv)*1.6);
    float radius=length(p);
    float angle=(s[4]-.5)*6.283+(hash(seed+3.)-.5)*1.2;
    // A steady rotation carries the inner ribbon through a full turn.
    // A travelling twist winds and unwinds the outer arms at different radii.
    float handed=(hash(seed+4.)>.5 ? 1. : -1.);
    float winding=6.2+3.6*sin(4.*clock-4.*radius)+1.2*sin(2.*clock+radius);
    float spin=handed*s[2]*winding*exp(-4.2*radius);
    float revolution=handed*s[27]*smoothstep(0.,.18,s[2]);
    if (s[25]==3.) {
        vec2 local=rotate(p,-.7854+angle*.28+spin*.21);
        float band=local.y*(3.+flow*4.)+s[1]*sin(local.x*4.);
        float n=floor(band);
        float f=fract(band);
        float drift=hash(vec2(n,4.));
        float along=local.x+.55*(drift-.5)+.17*n;
        float pool=exp(-6.*along*along-.38*n*n);
        vec3 pigment=palette(.5+.48*sin(5.*along+phase+n)+.25*(f-.5));
        float cut=smoothstep(0.,.026,f)*(1.-smoothstep(.94,1.,f));
        float shine=light(f,.068)+.4*light(1.-f,.21);
        return vec3(.045)+luminosity*pool*cut*(s[9]*pigment*(.28+shine+.42*sin(3.14*f))+s[10]*shine*palette(1.-f)+s[11]*pigment);
    }
    vec2 q=rotate(p,angle+spin+revolution);
    float bend=s[1]*(1.+.22*sin(2.*s[31]))*(.19*sin(q.x*4.8+phase)+.08*sin(q.x*2.1-phase));
    float d=q.y-bend;
    float spread=.032+flow*(.036+.34*abs(q.x));
    float t=.5+.44*sin(3.5*q.x+phase)+.22*d/spread;
    vec3 hue=palette(t);
    vec3 sky=palette(.5+.5*sin(3.8*uv.x-2.*uv.y+phase));
    vec3 c=vec3(.047,.049,.063)+sky*(.034+.14*s[11]);
    if (s[25]==2.) { c+=mix(palette(0.),palette(1.),smoothstep(-.5,.22,uv.y))*.67; }
    c+=s[11]*sky*light(d+.09,.32)*.66;
    // Asymmetric penumbra, coloured shoulder, white-hot filament.
    float side=mix(.24,1.,smoothstep(-.025,.025,d));
    float field=light(d,spread)*side;
    float edge=light(d,.003+.07*spread);
    float flare=light(q.x,.31);
    c+=luminosity*s[9]*(1.55*hue*field+(.42+.85*flare)*edge*(.42+.58*hue));
    c+=s[10]*s[9]*(hue+.25)*light(d,spread*1.9)*(.46+flare);
    float echo=d-spread*(1.6+.72*sin(5.*q.x+phase));
    c+=s[6]*s[9]*palette(1.-t)*light(echo,.68*spread)*.64;

    c+=cloud;
    // Overlapping banks catch grazing light on the far side.
    if (s[7]>0.) for(float i=0.;i<3.;i+=1.){
        vec2 ground=uv+(camera-uv)*(.28+i*.25);
        float bank=ground.y-.15-i*.11-.055*sin(ground.x*5.+phase+i*1.7)-ground.x*.08;
        float rim=light(bank,.04+i*.02);
        c=mix(c,sky*(.08+.44*rim),s[7]*smoothstep(-.012,.012,bank));
        c+=s[7]*rim*(hue+.12)*.62;
    }

    // A sphere can become a dark occulting disc with a grazing rim.
    if (s[8]>0.) {
        vec2 v=(p-(s[25]==1. ? vec2(0.) : vec2(.18*cos(phase),-.18)))/(s[8]*.47);
        float r=length(v);
        vec3 normal=vec3(v,sqrt(max(0.,1.-r*r)));
        vec3 sun=normalize(vec3(cos(phase),.76,-.35));
        float key=saturate(dot(normal,sun));
        float fresnel=pow(1.-normal.z,3.);
        vec3 reflected=palette(.5+.5*normal.y);
        vec3 surface=vec3(.038)+reflected*(.12+key)*(1.-s[16]);
        float limb=s[12]*light(r-1.,.058)*(.09+key*1.8);
        c=mix(surface+reflected*fresnel*s[12]*key,c,smoothstep(.985,1.015,r));
        c+=(reflected+.34)*limb+s[10]*reflected*light(r-1.,.32)*(.16+key*.65);
    }
    return c;
}

void main() {
    vec2 xy=vec2(gl_FragCoord.x,size.y-gl_FragCoord.y)-.5;
    vec2 uv=(xy+.5-.5*size)/size.y;
    vec2 shift=s[19]*.013*(uv+vec2(.14,.07));
    vec3 cloud=nebula(uv);
    vec3 c=scene(uv,cloud);
    if (s[19]>0.) { c=vec3(scene(uv+shift,cloud).r,c.g,scene(uv-shift,cloud).b); }
    if (s[13]>0.) {
        vec3 weights=vec3(.5,.5,1.);
        c+=s[13]*(starlight(stars(uv+3.,3.6,.29)*weights)*2.2+
                  starlight(stars(uv+5.,14.,.23)*weights));
    }
    float density=.5+.25*sin(17.*uv.x+sin(11.*uv.y)+s[0])+.25*cos(14.*uv.y-5.*uv.x);
    float fleck=motes(uv+7.,149.,.024+.12*density)+.5*motes(rotate(uv,.72)+9.,233.,.07*density);
    c+=s[15]*fleck*(.46+.54*palette(hash(floor(xy/4.))))*1.55;
    c+=colors[0]*.028;
    c*=exp2((s[23]-.5)*3.);
    c=mix(vec3(dot(c,vec3(.213,.715,.072))),c,2.*s[22]);
    c=(c-.36)*exp2((s[20]-.5)*2.)+.36;
    c*=exp(-s[24]*dot(uv,uv)*1.78);
    c=min(c,vec3(.78))+.22*(1.-exp(-max(c-.78,vec3(0.))/.22));
    vec2 g=floor(xy/(1.+4.*s[18]));
    vec4 grain=vec4(.5*(hash(g)+hash(g+41.)),hash(g+2.),hash(g+3.),hash(g+4.))-.5;
    float cutoff=s[35]*.28;
    c=max(vec3(0.),(c-cutoff)/(1.-cutoff));
    float mask=smoothstep(0.,.18,max(c.r,max(c.g,c.b)));
    c+=mask*s[17]*(grain.x*.62+grain.yzw*.15)*(.56+.72*sqrt(saturate(c.g)));
    pixel=vec4(c,1.);
}
