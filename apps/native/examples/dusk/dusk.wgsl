// screen: docs/screens/dusk.screen.md
// Seed, 24 base values, style, 8 phases, cache flag, black point, camera, 3 nebula controls, RGB stops and pixel dimensions.
@group(0) @binding(0) var<storage,read> s: array<f32>;
@group(0) @binding(1) var pixels: texture_storage_2d<bgra8unorm,write>;

// One seed pass writes random fields. Animation passes only read them.
@group(0) @binding(2) var<storage,read_write> film: array<vec4u>;

fn hash(p:vec2f)->f32 {
    var v = vec3u(bitcast<vec2u>(p),u32(s[0])+1u);
    v = v * 1664530u + 1013904223u;
    v += v.yzx * v.zxy;
    v ^= v >> vec3u(16u);
    v += v.yzx * v.zxy;
    return f32(v.x ^ v.y ^ v.z) / 4294967296.;
}

fn stop(i:u32)->vec3f {
    let j=40u+3u*i;
    return vec3f(s[j],s[j+1u],s[j+2u]);
}

fn palette(t:f32)->vec3f {
    let last=(arrayLength(&s)-42u)/3u-1u;
    let x=saturate(t)*f32(last);
    return mix(stop(u32(x)),stop(min(last,u32(x)+1u)),smoothstep(0.,1.,fract(x)));
}

fn rotate(p:vec2f,a:f32)->vec2f {
    return p*cos(a)+vec2f(-p.y,p.x)*sin(a);
}

fn light(d:f32,width:f32)->f32 {
    return exp(-abs(d)/width);
}

// Rare diffraction spikes sit above smaller, differently coloured grains.
fn stars(p:vec2f,scale:f32,probability:f32)->vec3f {
    let cell=floor(p*scale);
    let h=hash(cell);
    if h>probability { return vec3f(0.); }
    let offset=vec2f(hash(cell+17.),hash(cell+93.));
    let q=abs(fract(p*scale)-.22-.56*offset);
    let d=length(q);

    let power=1.-h/probability;
    let core=light(d,.006+.011*power);
    let ray=light(min(q.x,q.y),.002)*light(d,.066);
    return vec3f(core*(.35+power), (ray*2.5+light(d,.045))*(.35+power),offset.x);
}

fn starlight(packed:u32)->vec3f {
    let energy=unpack4x8unorm(packed);
    let tint=palette(energy.z);
    return (energy.x*(1.+tint)+energy.y*s[14]*(.7+tint)) * 2.;
}

// Irregular clusters of dim motes, with a few larger highlights.
// Two incommensurate scales break up the cell pattern. Sample once per seed.
fn motes(p:vec2f,scale:f32,frequency:f32)->f32 {
    let grid=p*scale;
    let cell=floor(grid);
    let h=hash(cell+27.);
    if h>frequency {return 0.;}
    let center=.16+.68*vec2f(hash(cell+10.),hash(cell+36.));
    let delta=fract(grid)-center;
    let weight=hash(cell+11.);
    let sigma=(.36+.48*weight*weight)*scale/s[arrayLength(&s)-1u];
    let energy=exp(-dot(delta,delta)/(.5*sigma*sigma));
    return energy*(.12+.82*pow(weight,4.));
}

// Smooth lattice noise over the sky, independent of the pixel grid and film.
fn gas(p:vec2f)->f32 {
    let cell=floor(p);
    let t=fract(p);
    let w=t*t*(3.-2.*t);
    let a=mix(hash(cell),hash(cell+vec2f(1.,0.)),w.x);
    let b=mix(hash(cell+vec2f(0.,1.)),hash(cell+1.),w.x);
    return 2.*mix(a,b,w.y)-1.;
}

// Separate periodic clocks keep rate edits continuous across the phase wrap.
// Depth scales translation only, so distant gas lags the foreground.
fn cameraPoint(uv:vec2f,depth:f32)->vec2f {
    let position=vec2f(.29*sin(2.*s[28]),.16*sin(3.*s[28]));
    let dolly=.78*sin(2.*s[29]);
    let roll=.91*sin(s[30])+.09*sin(3.*s[30]);
    let zoom=exp2(1.-2.*s[5]+s[36]*dolly);
    return rotate(uv,s[36]*roll)*zoom+s[36]*depth*position;
}

// A warped sheet of luminous gas with narrow folds and absorbing dust lanes.
// Sample once per pixel, shared across the three chromatic lens rays.
fn nebula(uv:vec2f)->vec3f {
    if s[37]==0. {return vec3f(0.);}
    let seed=vec2f(s[0],12.);
    let drift=vec2f(sin(s[32]),cos(s[32]));
    let sky=cameraPoint(uv,.7);
    let center=(vec2f(hash(seed+13.),hash(seed+14.))-.5)*vec2f(.42,.25);
    let p=(sky-center)*exp2(1.-2.*s[38])*(1.+s[3]*dot(uv,uv));
    let angle=(s[4]-.5)*6.283+(hash(seed+15.)-.5)*1.9;
    let q=rotate(p,angle+s[2]*(2.6+.7*sin(s[26]))*exp(-3.*length(p))+.16*sin(s[27]));
    let base=q*vec2f(2.6,3.3)+vec2f(23.,14.)+.32*drift;
    let warp=vec2f(gas(base),gas(base.yx+37.));
    var v=base+(.18+.58*s[1])*warp+.22*drift.yx;
    let billow=gas(v);
    v+=.24*vec2f(billow,gas(v+61.));
    var detail=0.;
    var weight=.54;
    for(var i=0;i<6;i++){
        v=vec2f(.8*v.x-.6*v.y,.6*v.x+.8*v.y)*2.12+13.7;
        detail+=weight*gas(v);
        weight*=.64;
    }
    let fold=warp.y*.36+billow*.48+detail*s[39];
    let y=q.y+.11*warp.x+.09*fold;
    let envelope=exp(-1.95*q.x*q.x-9.*y*y);
    let density=smoothstep(-.48,.92,fold+.42*envelope);
    let edge=light(fold-.24,.085+.08*(1.-s[39]));
    let lane=smoothstep(.015,.21,abs(fold+.21));
    let tint=palette(.5+.44*warp.x+.28*billow+.22*q.x);
    let glow=palette(.5+.43*sin(4.*q.x+warp.y+fold));
    let emission=tint*density*(.34+.73*lane)+(.16+glow)*edge*s[39]*.74;
    let halo=s[10]*glow*(.16+.58*density);
    return s[37]*envelope*(emission+halo)*(.24+.76*lane)*(1.08+.12*sin(3.*s[33]));
}

// A rotating field compresses the band near its turning point.
fn scene(uv:vec2f,cloud:vec3f)->vec3f {
    let seed=vec2f(s[0],12.);
    let clock=s[26]; // winding, revolution, pan, zoom, roll, bend, current, light
    let phase=hash(seed)*6.283+.8*sin(2.*s[31]);
    let flow=s[6]*(1.+.23*sin(2.*s[32]));
    let luminosity=1.+.12*sin(3.*s[33]);
    let center=(vec2f(hash(seed+1.),hash(seed+2.))-.5)*vec2f(.44,.30);
    let camera=cameraPoint(uv,1.);
    let p=(camera-center)*(1.+s[3]*dot(uv,uv)*1.6);
    let radius=length(p);
    let angle=(s[4]-.5)*6.283+(hash(seed+3.)-.5)*1.2;
    // A steady rotation carries the inner ribbon through a full turn.
    // A travelling twist winds and unwinds the outer arms at different radii.
    let handed=select(-1.,1.,hash(seed+4.)>.5);
    let winding=6.2+3.6*sin(4.*clock-4.*radius)+1.2*sin(2.*clock+radius);
    let spin=handed*s[2]*winding*exp(-4.2*radius);
    let revolution=handed*s[27]*smoothstep(0.,.18,s[2]);
    var facets=vec3f(0.);
    if s[25]==3. {
        let local=rotate(p,-.7854+angle*.28+spin*.21);
        let band=local.y*(3.+flow*4.)+s[1]*sin(local.x*4.);
        let n=floor(band);
        let f=fract(band);
        let drift=hash(vec2f(n,4.));
        let along=local.x+.55*(drift-.5)+.17*n;
        let pool=exp(-6.*along*along-.38*n*n);
        let pigment=palette(.5+.48*sin(5.*along+phase+n)+.25*(f-.5));
        let cut=smoothstep(0.,.026,f)*(1.-smoothstep(.94,1.,f));
        let shine=light(f,.068)+.4*light(1.-f,.21);
        facets=vec3f(.045)+luminosity*pool*cut*(s[9]*pigment*(.28+shine+.42*sin(3.14*f))+s[10]*shine*palette(1.-f)+s[11]*pigment);
    }
    let q=rotate(p,angle+spin+revolution);
    let bend=s[1]*(1.+.22*sin(2.*s[31]))*(.19*sin(q.x*4.8+phase)+.08*sin(q.x*2.1-phase));
    let d=q.y-bend;
    let spread=.032+flow*(.036+.34*abs(q.x));
    let t=.5+.44*sin(3.5*q.x+phase)+.22*d/spread;
    let hue=palette(t);
    let sky=palette(.5+.5*sin(3.8*uv.x-2.*uv.y+phase));
    var c=vec3f(.047,.049,.063)+sky*(.034+.14*s[11]);
    if s[25]==2. { c+=mix(palette(0.),palette(1.),smoothstep(-.5,.22,uv.y))*.67; }
    c+=s[11]*sky*light(d+.09,.32)*.66;
    // Asymmetric penumbra, coloured shoulder, white-hot filament.
    let side=mix(.24,1.,smoothstep(-.025,.025,d));
    let field=light(d,spread)*side;
    let edge=light(d,.003+.07*spread);
    let flare=light(q.x,.31);
    c+=luminosity*s[9]*(1.55*hue*field+(.42+.85*flare)*edge*(.42+.58*hue));
    c+=s[10]*s[9]*(hue+.25)*light(d,spread*1.9)*(.46+flare);
    let echo=d-spread*(1.6+.72*sin(5.*q.x+phase));
    c+=s[6]*s[9]*palette(1.-t)*light(echo,.68*spread)*.64;

    if s[25]==3. { c=facets; }
    c+=cloud;
    // Overlapping banks catch grazing light on the far side.
    for(var i=0.;i<3.;i+=1.){
        let ground=uv+(camera-uv)*(.28+i*.25);
        let bank=ground.y-.15-i*.11-.055*sin(ground.x*5.+phase+i*1.7)-ground.x*.08;
        let rim=light(bank,.04+i*.02);
        c=mix(c,sky*(.08+.44*rim),s[7]*smoothstep(-.012,.012,bank));
        c+=s[7]*rim*(hue+.12)*.62;
    }

    // A sphere can become a dark occulting disc with a grazing rim.
    if s[8]>0. {
        let v=(p-select(vec2f(.18*cos(phase),-.18),vec2f(0.),s[25]==1.))/(s[8]*.47);
        let r=length(v);
        let normal=vec3f(v,sqrt(max(0.,1.-r*r)));
        let sun=normalize(vec3f(cos(phase),.76,-.35));
        let key=saturate(dot(normal,sun));
        let fresnel=pow(1.-normal.z,3.);
        let reflected=palette(.5+.5*normal.y);
        let surface=vec3f(.038)+reflected*(.12+key)*(1.-s[16]);
        let limb=s[12]*light(r-1.,.058)*(.09+key*1.8);
        c=mix(surface+reflected*fresnel*s[12]*key,c,smoothstep(.985,1.015,r));
        c+=(reflected+.34)*limb+s[10]*reflected*light(r-1.,.32)*(.16+key*.65);
    }
    return c;
}

@compute @workgroup_size(8,8)
fn main(@builtin(global_invocation_id) id:vec3u){
    let xy=vec2f(id.xy);
    let end=arrayLength(&s);
    let size=vec2u(u32(s[end-2u]),u32(s[end-1u]));
    if any(id.xy>=size){return;}
    let index=id.y*size.x+id.x;
    let uv=(xy+.5-.5*vec2f(size))/f32(size.y);
    if s[34]>0. {
        let density=.5+.25*sin(17.*uv.x+sin(11.*uv.y)+s[0])+.25*cos(14.*uv.y-5.*uv.x);
        let fleck=motes(uv+7.,149.,.024+.12*density)+.5*motes(rotate(uv,.72)+9.,233.,.07*density);
        let grain=vec4f(.5*(hash(xy)+hash(xy+41.)),hash(xy+2.),hash(xy+3.),hash(xy+4.));
        film[index]=vec4u(pack4x8unorm(grain),pack2x16unorm(vec2f(fleck,hash(floor(xy/4.)))),
            pack4x8unorm(vec4f(stars(uv+3.,3.6,.29)*vec3f(.5,.5,1.),0.)),
            pack4x8unorm(vec4f(stars(uv+5.,14.,.23)*vec3f(.5,.5,1.),0.)));
        return;
    }
    let shift=s[19]*.013*(uv+vec2f(.14,.07));
    let cloud=nebula(uv);
    var c=scene(uv,cloud);
    if s[19]>0. { c=vec3f(scene(uv+shift,cloud).r,c.g,scene(uv-shift,cloud).b); }
    let staticLayer=film[index];
    c+=s[13]*(starlight(staticLayer.z)*2.2+starlight(staticLayer.w));
    let dust=unpack2x16unorm(staticLayer.y);
    c+=s[15]*dust.x*(.46+.54*palette(dust.y))*1.55;
    let count=(arrayLength(&s)-42u)/3u;
    var ambient=vec3f(0.);
    for(var i=0u;i<count;i++){ambient+=stop(i);}
    c+=ambient*(.028/f32(count));
    c*=exp2((s[23]-.5)*3.)*vec3f(1.+(s[21]-.5)*.86,1.,1.-(s[21]-.5)*.86);
    c=mix(vec3f(dot(c,vec3f(.213,.715,.072))),c,2.*s[22]);
    c=(c-.36)*exp2((s[20]-.5)*2.)+.36;
    c*=exp(-s[24]*dot(uv,uv)*1.78);
    c=min(c,vec3f(.78))+.22*(1.-exp(-max(c-.78,vec3f(0.))/.22));
    let grain=vec2u(xy/(1.+4.*s[18]));
    let sample=unpack4x8unorm(film[grain.y*size.x+grain.x].x)-.5;
    let cutoff=s[35]*.28;
    c=max(vec3f(0.),(c-cutoff)/(1.-cutoff));
    let mask=smoothstep(0.,.18,max(c.r,max(c.g,c.b)));
    c+=mask*s[17]*(sample.x*.62+sample.yzw*.15)*(.56+.72*sqrt(saturate(c.g)));
    textureStore(pixels,id.xy,vec4f(c,1.));
}
