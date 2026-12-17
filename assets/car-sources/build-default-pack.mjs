// Original ReverseRally SD geometry and handling, packed with the HD bodies in
// the GLBs beside this script. No reference car assets are read.
// Node 18+. Run from any directory; --check verifies the committed outputs.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { createHash } from 'node:crypto';
import assert from 'node:assert/strict';

const source = path.dirname(fileURLToPath(import.meta.url));
const check = process.argv.slice(2).includes('--check');
assert(process.argv.slice(2).every(a => a === '--check'), 'Usage: node build-default-pack.mjs [--check]');
// Palette entries: 0 and 4 are the driver's primary and secondary colours.
const P = { body: 0, accent: 4, tyre: 168, glass: 169, lamp: 29 };
// An HD body is at most this many triangles. The game draws the wheels and head.
const HD_BODY_TRIANGLES = 128;
// Dimensions are collision half-extents. Meshes are designed above ground, then
// translated by centerHeight into the car-local physics coordinate system.
const specs = [
  {name:'Marshal', color:'D6584D', centerHeight:.71, dimensions:[1.02,.62,1.94], wheel:[1.06,.51,.96,.51], head:[0,1.23,-.20], handling:[3.4,48,620,51,.42,520,1.02,3.9], grip:[2.00,1.55], surface:'mixed'},
  {name:'Pip', color:'E2BA49', centerHeight:.59, dimensions:[1.02,.65,1.93], wheel:[.97,.34,1.25,.34], head:null, handling:[2.1,12,290,44,.24,460,.96,4.5], grip:[1.85,1.40], surface:'road'},
  {name:'Manta', color:'D9DFE6', centerHeight:.58, dimensions:[1.19,.48,2.52], wheel:[1.02,.34,1.63,.34], head:null, handling:[1.9,115,750,61,.12,650,.86,4.8], grip:[2.10,.92], surface:'circuit'},
  {name:'Arrow', color:'E46B7E', centerHeight:.59, dimensions:[.97,.48,2.12], wheel:[1.04,.38,1.38,.38], head:[0,1.00,-.24], handling:[2.1,155,690,60,.10,520,.94,4.8], grip:[2.20,.86], surface:'circuit'},
  {name:'Bracken', color:'D67051', centerHeight:.68, dimensions:[1.10,.76,1.88], wheel:[1.05,.41,1.22,.41], head:null, handling:[2.5,36,570,50,.70,620,.86,3.2], grip:[1.83,1.70], surface:'mixed'},
  {name:'Dune', color:'C9C35C', centerHeight:.80, dimensions:[.82,.78,1.62], wheel:[1.07,.51,1.05,.51], head:[0,1.20,-.25], handling:[2.8,8,340,44,.62,390,.98,3.6], grip:[1.60,1.88], surface:'loose'},
  {name:'Vireo', color:'5AA893', centerHeight:.59, dimensions:[1.02,.58,2.02], wheel:[.96,.34,1.31,.34], head:[-.35,.96,-.32], handling:[1.8,18,330,49,.38,430,1.00,4.2], grip:[1.95,1.12], surface:'road'},
  {name:'Hammer', color:'AC8BC9', centerHeight:.64, dimensions:[1.17,.73,2.70], wheel:[1.09,.38,1.48,.38], head:null, handling:[3.0,25,990,62,.52,1050,.88,4.3], grip:[1.87,1.12], surface:'road'},
];
const sub = (a,b) => a.map((v,i) => v-b[i]);
const cross = (a,b) => [a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]];
const dot = (a,b) => a.reduce((s,v,i) => s+v*b[i],0);
const unit = v => v.map(x => x/Math.hypot(...v));
const average = ps => ps[0].map((_,i) => ps.reduce((s,p) => s+p[i],0)/ps.length);
const sha = b => createHash('sha256').update(b).digest('hex');
class Mesh {
  vertices=[]; triangles=[]; lookup=new Map();
  vertex(p) {
    p=p.map(v => Math.fround(Math.abs(v)<1e-9 ? 0 : v));
    const key=p.join(',');
    if(!this.lookup.has(key)){this.lookup.set(key,this.vertices.length);this.vertices.push(p);}
    return this.lookup.get(key);
  }
  face(points, paint=P.body, outward=null) {
    if(outward && dot(cross(sub(points[1],points[0]),sub(points[2],points[0])),outward)<0)points=[...points].reverse();
    const ids=points.map(p=>this.vertex(p));
    for(let i=1;i+1<ids.length;i++) {
      const v=[ids[0],ids[i],ids[i+1]];
      assert(Math.hypot(...cross(sub(this.vertices[v[1]],this.vertices[v[0]]),sub(this.vertices[v[2]],this.vertices[v[0]])))>1e-9,'Degenerate authored triangle');
      this.triangles.push({v,paint});
    }
  }
  // [z, lower half-width, bottom y, upper half-width, top y], rear to front.
  loft(sections,paint=P.body,x=0,front=paint) {
    const rings=sections.map(([z,bw,by,tw,ty])=>[[x-bw,by,z],[x+bw,by,z],[x+tw,ty,z],[x-tw,ty,z]]);
    this.hull(rings,paint,front);
  }
  hull(rings,paint=P.body,front=paint) {
    const n=rings[0].length;
    assert(rings.every(r=>r.length===n));
    for(let j=0;j+1<rings.length;j++)for(let k=0;k<n;k++)this.face([rings[j][k],rings[j][(k+1)%n],rings[j+1][(k+1)%n],rings[j+1][k]],k===0?P.tyre:paint);
    this.face([...rings[0]].reverse(),paint);if(front!==null)this.face(rings.at(-1),front);
  }
  cabin(zr,zf,rr,rf,by,ry,bw,rw,roof=P.body) {
    const v=[[-bw,by,zr],[bw,by,zr],[bw,by,zf],[-bw,by,zf],[-rw,ry,rr],[rw,ry,rr],[rw,ry,rf],[-rw,ry,rf]];
    const center=average(v);
    for(const [f,paint] of [[[0,1,5,4],P.glass],[[1,2,6,5],P.glass],[[2,3,7,6],P.glass],[[3,0,4,7],P.glass],[[4,5,6,7],roof]]){const ps=f.map(i=>v[i]);this.face(ps,paint,sub(average(ps),center));}
  }
}

function marshal(m) {
  m.loft([[-1.46,.19,.65,.10,.76],[-.75,.53,.55,.18,1.04],[-.08,.98,.54,.42,.96],[.67,.36,.57,.12,.91],[1.94,.035,.68,.012,.71]]);
  m.face([[-.34,.975,-.16],[.34,.975,-.16],[.22,1.015,-.43],[-.22,1.015,-.43]],P.tyre,[0,1,0]);
}

function pip(m) {
  m.loft([[-1.93,.92,.29,.92,.72],[.68,1.02,.25,1.00,.72],[1.93,.94,.30,.91,.69]]);
  m.cabin(-1.79,.66,-1.12,.12,.73,1.23,.90,.73);
  m.face([[-.78,1.255,-1.20],[.78,1.255,-1.20],[.78,1.255,-1.04],[-.78,1.255,-1.04]],P.body,[0,1,0]);
  m.face([[-.72,.39,1.938],[.72,.39,1.938],[.72,.53,1.938],[-.72,.53,1.938]],P.tyre,[0,0,1]);
}

function manta(m) {
  // The floor shares the low inner pod corners. Spending those saved
  // vertices on the upper profile gives each wheel a fairing, a low waist
  // between the axles, and a sloping run down to both ends.
  m.face([[-.66,.30,-2.48],[.66,.30,-2.48],[.66,.28,2.48],[-.66,.28,2.48]],P.body,[0,1,0]);
  for(const x of [-.90,.90]){
    const v=[-1,1].flatMap(s=>[[x+s*.24,.30,-2.48],[x+s*.29,.83,-1.58],[x+s*.25,.52,-.25],[x+s*.29,.85,1.48],[x+s*.24,.28,2.48]]);
    // Split the concave sides at the waist to keep triangles inside the
    // profile. The upper strips follow it; hidden pod undersides are open.
    for(const offset of [0,5])for(const f of [[0,1,2],[0,2,4],[2,3,4]])m.face(f.map(i=>v[i+offset]),P.body,[offset===0?-1:1,0,0]);
    for(let i=0;i<4;i++)m.face([v[i],v[i+1],v[i+6],v[i+5]],P.body,[0,1,0]);
  }
  // Six-vertex canopy, a triangular longitudinal section with tapered roof.
  const v=[[-.46,.54,-1.12],[.46,.54,-1.12],[-.20,1.02,-.35],[.20,1.02,-.35],[-.46,.54,.88],[.46,.54,.88]];
  for(const f of [[0,1,3,2],[2,3,5,4],[0,2,4],[1,5,3]]){const ps=f.map(i=>v[i]);m.face(ps,P.glass,sub(average(ps),average(v)));}
  m.face([[-1.23,1.01,-2.38],[1.23,1.01,-2.38],[1.23,1.01,-1.95],[-1.23,1.01,-1.95]],P.accent,[0,1,0]);
}

function arrow(m) {
  // A compact wedge around a dark cockpit, with solid pods tapering toward
  // the rear axle. Shared corners leave room for a separate rear wing mount.
  const rear=[[-.34,.26,-.60],[.34,.26,-.60],[.28,.84,-.60],[-.28,.84,-.60]];
  const front=[[-.31,.28,.50],[.31,.28,.50],[.25,.79,.50],[-.25,.79,.50]];
  const nose=[[0,.25,2.12],[0,.31,2.12]],tail=[[0,.26,-1.78],[0,.45,-1.78]];
  m.face([rear[0],rear[1],front[1],front[0]],P.tyre,[0,-1,0]);
  m.face([rear[3],rear[2],front[2],front[3]],P.tyre,[0,1,0]);
  for(const [ring,end] of [[front,nose],[rear,tail]]){
    m.face([ring[0],ring[1],end[0]],P.tyre,[0,-1,0]);
    for(const [a,b,s] of [[0,3,-1],[1,2,1]])m.face([ring[a],ring[b],end[1],end[0]],P.body,[s,0,0]);
    m.face([ring[3],ring[2],end[1]],P.body,[0,1,0]);
  }
  for(const s of [-1,1]){
    const [a,b]=s<0?[0,3]:[1,2],v=[rear[a],rear[b],front[b],front[a],[s*.46,.26,-1.02],[s*.46,.46,-1.02],[s*.81,.58,.50],[s*.81,.28,.50]],center=average(v);
    for(const f of [[0,4,5,1],[1,5,6,2],[2,6,7,3],[4,7,6,5]]){const ps=f.map(i=>v[i]);m.face(ps,P.body,sub(average(ps),center));}
  }
  m.face([tail[1],[-.06,.96,-1.78],[.06,.96,-1.78]],P.tyre,[0,0,1]);
  m.face([[-1.08,.29,1.87],[1.08,.29,1.87],[1.08,.29,2.12],[-1.08,.29,2.12]],P.accent,[0,1,0]);
  m.face([[-.86,.96,-2.02],[.86,.96,-2.02],[.86,.96,-1.62],[-.86,.96,-1.62]],P.accent,[0,1,0]);
}

function bracken(m) {
  const deck=z=>z<=.62?.85+(z+1.88)/2.50*.06:.91-(z-.62)/1.26*.14;
  m.loft([[-1.88,.87,.35,.92,.85],[.62,.90,.32,1.00,.91],[1.88,.88,.34,.92,.77]]);
  const glassX=y=>.67+(1.42-y)*.22/.51,rearBase=deck(-1.18);
  const cabin=[[-glassX(rearBase),rearBase,-1.18],[glassX(rearBase),rearBase,-1.18],[.89,deck(.62),.62],[-.89,deck(.62),.62],[-.67,1.42,-.69],[.67,1.42,-.69],[.67,1.42,.09],[-.67,1.42,.09]],center=average(cabin);
  for(const [f,paint] of [[[0,1,5,4],P.glass],[[1,2,6,5],P.glass],[[2,3,7,6],P.glass],[[3,0,4,7],P.glass],[[4,5,6,7],P.body]]){const ps=f.map(i=>cabin[i]);m.face(ps,paint,sub(average(ps),center));}
  const wing=[[-.96,1.20,-1.84],[.96,1.20,-1.84],[.96,1.17,-1.52],[-.96,1.17,-1.52]];
  m.face(wing,P.accent,[0,1,0]);
  for(const s of [-1,1])m.face([[s*.92,.85,-1.88],[s*.96,1.20,-1.84],[s*.96,1.17,-1.52]],P.body,[s,0,0]);
  const grille=[[-.56,.61,1.888],[.56,.61,1.888],[.56,.73,1.888],[-.56,.73,1.888]];
  m.face(grille,P.tyre,[0,0,1]);
  m.face([[-.62,.40,1.888],[.62,.40,1.888],grille[1],grille[0]],P.tyre,[0,0,1]);
  for(const s of [-1,1])m.face([[s*.92,.77,1.88],grille[s<0?3:2],grille[s<0?0:1]],P.lamp,[0,0,1]);
}

function dune(m) {
  m.loft([[-1.46,.53,.57,.46,.91],[1.62,.34,.53,.28,.69]]);
  // A single solid rear hoop, with its feet inside the body shoulders.
  const rings=[-.77,-.69].map(z=>[[-.41,.76,z],[-.41,1.52,z],[.41,1.52,z],[.41,.76,z],[-.32,.76,z],[-.32,1.43,z],[.32,1.43,z],[.32,.76,z]]);
  for(let j=0;j<2;j++)for(const f of [[0,1,5,4],[1,2,6,5],[2,3,7,6]])m.face(f.map(i=>rings[j][i]),P.accent,[0,0,j===0?-1:1]);
  for(const [a,b,n] of [[0,1,[-1,0,0]],[1,2,[0,1,0]],[2,3,[1,0,0]],[4,5,[1,0,0]],[5,6,[0,-1,0]],[6,7,[-1,0,0]],[0,4,[0,-1,0]],[3,7,[0,-1,0]]])m.face([rings[0][a],rings[0][b],rings[1][b],rings[1][a]],P.accent,n);
}

function vireo(m) {
  // Narrow sills and a low bonnet between raised wheel shoulders. Two
  // bonnet-centre vertices replace hidden floor faces within the SD budget.
  const rings=[[-2.02,.67,.28,.72,.57],[-1.12,.82,.22,.92,.70],[.72,.78,.20,.87,.66],[1.62,.78,.24,.94,.73],[2.02,.67,.24,.68,.48]].map(([z,bw,by,tw,ty])=>[[-bw,by,z],[bw,by,z],[tw,ty,z],[-tw,ty,z]]);
  for(let j=0;j<4;j++)for(let k=0;k<4;k++)if(!(j===2&&k===2)&&!(k===0&&(j===1||j===2)))m.face([rings[j][k],rings[j][(k+1)%4],rings[j+1][(k+1)%4],rings[j+1][k]],k===0?P.tyre:P.body);
  m.face([...rings[0]].reverse());m.face(rings[4],P.tyre);
  const a=rings[2][3],b=rings[2][2],c=rings[3][2],d=rings[3][3],e=[0,.65,.72],f=[0,.61,1.62];
  for(const ps of [[a,e,f,d],[e,b,c,f],[a,b,e],[c,d,f]])m.face(ps,P.body,[0,1,0]);
  m.face([[-.65,.715,-.98],[.65,.715,-.98],[.65,.685,.40],[-.65,.685,.40]],P.tyre,[0,1,0]);
  m.face([[-.73,.69,.48],[.73,.69,.48],[.59,1.02,.04],[-.59,1.02,.04]],P.glass,[0,1,1]);
}

function hammer(m) {
  m.loft([[-2.70,1.10,.32,1.09,.78],[-.81,1.17,.27,1.17,.83],[2.28,1.10,.34,1.08,.78]],P.body,0,P.tyre);
  m.cabin(-1.94,.48,-.94,-.12,.85,1.43,1.00,.81);
  for(const s of [-1,1])m.face([[s*.19,.815,.57],[s*.40,.815,.57],[s*.40,.787,2.17],[s*.19,.787,2.17]],P.accent,[0,1,0]);
}

const sdBodies={Marshal:marshal,Pip:pip,Manta:manta,Arrow:arrow,Bracken:bracken,Dune:dune,Vireo:vireo,Hammer:hammer};
function wheels(s) {const [x,y,z,r]=s.wheel;return [[x,y,z],[-x,y,z],[x,y,-z],[-x,y,-z]].map(position=>({position,radius:r}));}
function makeMesh(s) {
  const m=new Mesh();
  sdBodies[s.name](m);
  m.vertices=m.vertices.map(p=>p.map((v,i)=>Math.fround(v-(i===1?s.centerHeight:0))));
  assert(m.vertices.flat().every(Number.isFinite));
  assert(m.vertices.length<=30&&m.triangles.length<=40,`${s.name} SD: ${m.vertices.length} vertices / ${m.triangles.length} triangles`);
  return m;
}
function handling(s) {
  const [t,g]=s.grip,loose=s.surface==='mixed'||s.surface==='loose';
  const grip=[.55,t,t+.05,g*.78,g*.93,g,g*1.03,g*.92,g,loose?1.15:.80,loose?.62:.42,t*.93,t*.96,g*.81];
  const slowdown=s.surface==='loose'?[.12,.14,.14,.22,.23,.14,.18,.30,.25,.48,.20,.12,.12,.20]:loose?[.12,.10,.10,.25,.28,.17,.21,.50,.36,.48,.18,.10,.10,.25]:[.12,.10,.10,.40,.38,.23,.27,1.10,.70,.80,.18,.12,.12,.38];
  return {grip,slowdown,performance:s.handling};
}
function record(s,m) {
  const b=Buffer.alloc(1344),f=(o,v)=>b.writeFloatLE(v,o),vec=(o,p)=>p.forEach((v,j)=>f(o+j*4,v));
  b.write(s.name,0,'ascii');vec(0x10,s.dimensions);
  const h=handling(s);for(const [offset,values] of [[0x2c,h.grip],[0x64,h.slowdown],[0x9c,h.performance]])values.forEach((v,j)=>f(offset+j*4,v));
  const ws=wheels(s);ws.forEach((w,i)=>{f(0x1c+i*4,w.radius);vec(0x504+i*12,[w.position[0],w.position[1]-s.centerHeight,w.position[2]]);});
  b[0xbc]=m.vertices.length;b[0xbd]=4;b[0xbe]=m.triangles.length*3;b[0xbf]=6;b[0xc0]=s.head?0:1;
  vec(0x534,s.head?[s.head[0],s.head[1]-s.centerHeight,s.head[2]]:[0,0,0]);
  const normals=m.vertices.map(()=>[0,0,0]);
  m.triangles.forEach((t,i)=>{
    // GR record winding is opposite glTF. Authored normals point outwards.
    b.set([t.v[0],t.v[2],t.v[1]],0xc1+i*3);b[0x139+i]=t.paint;
    const n=unit(cross(sub(m.vertices[t.v[1]],m.vertices[t.v[0]]),sub(m.vertices[t.v[2]],m.vertices[t.v[0]])));
    for(const v of t.v)n.forEach((x,j)=>normals[v][j]+=x);
  });
  m.vertices.forEach((v,i)=>{vec(0x180+i*12,v);const n=normals[i];vec(0x2e8+i*12,Math.hypot(...n)>1e-9?unit(n):[0,1,0]);});
  const [x,,z]=s.dimensions;[[-x,0,-z],[x,0,-z],[x,0,z],[-x,0,z]].forEach((p,i)=>vec(0x450+i*12,p));b.set([0,1,2,0,2,3],0x161);
  return b;
}
// The HD bodies are modelled by hand and kept as the GLBs beside this script.
// They are packed byte for byte; this only checks what the pack relies on.
function hdBody(s) {
  const file=path.join(source,`${s.name}.glb`),glb=fs.readFileSync(file);
  assert(glb.toString('latin1',0,4)==='glTF'&&glb.readUInt32LE(4)===2&&glb.readUInt32LE(8)===glb.length&&glb.toString('latin1',16,20)==='JSON',`${file} is not a GLB`);
  const doc=JSON.parse(glb.toString('utf8',20,20+glb.readUInt32LE(12)));
  assert(!doc.images&&!doc.textures&&!doc.samplers,`${s.name}: HD bodies carry no texture`);
  const roots=doc.scenes[doc.scene??0].nodes.map(i=>doc.nodes[i]);
  assert(roots.length===1&&roots[0].extras?.rr_wheel_style==='cylinder'&&roots[0].extras?.rr_head_style==='sphere',`${s.name}: the game draws the wheels and head`);
  let triangles=0;
  for(const mesh of doc.meshes)for(const p of mesh.primitives){
    assert((p.mode??4)===4&&!('TEXCOORD_0' in p.attributes),`${s.name}: plain untextured triangles`);
    const count=doc.accessors[p.indices??p.attributes.POSITION].count;
    assert(count%3===0);triangles+=count/3;
  }
  assert(triangles<=HD_BODY_TRIANGLES,`${s.name} HD body: ${triangles} triangles`);
  assert(doc.materials.every(m=>Number.isInteger(m.extras?.rr_palette_index)),`${s.name}: every material names a palette entry`);
  assert(doc.materials.some(m=>m.extras.rr_palette_index===P.body),`${s.name}: no driver paint`);
  const {rr_wheel_width: width, rr_wheel_rim: rim, rr_wheel_radius: radius} = roots[0].extras;
  const validWidth = v => Number.isFinite(v) && Math.fround(v) > 0 && v <= 100;
  if (width !== undefined) {
    const valid = Array.isArray(width)
      ? width.length === 4 && width.some(validWidth) && width.every(v => v === null || validWidth(v))
      : validWidth(width);
    assert(valid, `${s.name}: invalid cylinder width`);
  }
  assert(rim?.style === 'disc' && Object.keys(rim).every(k => ['style','size','color','hole'].includes(k)),
    `${s.name}: expected a disc rim`);
  assert(Number.isFinite(rim.size) && Math.fround(rim.size) > 0 && rim.size <= 1, `${s.name}: invalid rim size`);
  assert(Number.isInteger(rim.color) && rim.color >= 8 && rim.color <= 255, `${s.name}: expected fixed rim paint`);
  assert(rim.hole === undefined || (Number.isFinite(rim.hole) && Math.fround(rim.hole) > 0 &&
    Math.fround(rim.hole) < Math.fround(rim.size)), `${s.name}: invalid rim hole`);
  return {glb,triangles,wheelRadius:radius??null,wheelWidth:width??null,wheelRim:rim};
}

// Build all outputs before publishing any. --check never writes files.
const outputs=new Map(),records=[],models=[],payload=[],inventory=[];let offset=0;
for(const [i,s] of specs.entries()) {
  const sd=makeMesh(s),r=record(s,sd),hd=hdBody(s),g=hd.glb;records.push(r);payload.push(g);
  models.push({car_index:i,appearance_sha256:sha(Buffer.concat([r.subarray(0x1c,0x2c),r.subarray(0xbc)])),payload_offset:offset,payload_length:g.length,payload_sha256:sha(g)});offset+=g.length;
  inventory.push({name:s.name,sd_vertices:sd.vertices.length,sd_triangles:sd.triangles.length,hd_triangles:hd.triangles,hd_wheel_radius:hd.wheelRadius,hd_wheel_width:hd.wheelWidth,hd_wheel_rim:hd.wheelRim,color:s.color,handling:handling(s)});
}
const prefix=Buffer.alloc(8);prefix.writeUInt32LE(1344);prefix.writeUInt32LE(specs.length,4);
const manifest=Buffer.from(JSON.stringify({models})),envelope=Buffer.alloc(24);envelope.write('RRHDGLB\0');envelope.writeUInt32LE(1,8);envelope.writeUInt32LE(manifest.length,12);envelope.writeBigUInt64LE(BigInt(offset),16);
const pack=Buffer.concat([prefix,...records,envelope,manifest,...payload]);assert(pack.length<16*1024*1024);
outputs.set(path.join(source,'../cars/RR/ReverseRally.car'),pack);
outputs.set(path.join(source,'rr-default.json'),Buffer.from(JSON.stringify({pack:'ReverseRally.car',cars:inventory},null,2)+'\n'));
for(const [file,bytes] of outputs){if(check){assert(fs.readFileSync(file).equals(bytes),`Stale generated asset: ${file}`);}else{const tmp=`${file}.${process.pid}.tmp`;try{fs.writeFileSync(tmp,bytes,{flag:'wx'});fs.renameSync(tmp,file);}finally{if(fs.existsSync(tmp))fs.unlinkSync(tmp);}}}
console.table(inventory.map(({name,sd_vertices,sd_triangles,hd_triangles,hd_wheel_radius})=>({name,sd_vertices,sd_triangles,hd_triangles,hd_wheel_radius})));
console.log(`${check?'Verified':'Wrote'} ${specs.length} original cars, ${pack.length} bytes; HD counts are body triangles, the game draws wheels and heads.`);
