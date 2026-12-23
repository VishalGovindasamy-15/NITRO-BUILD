import {RoundedBoxGeometry} from 'three/addons/geometries/RoundedBoxGeometry.js';
import * as T from 'three';
import type {Layer,Snapshot} from './types';
const tau=2*Math.PI;

// A tooth is sampled on the involute of the base circle. Units here are modules.
function wheel(teeth:number,depth:number){
  const profile=new T.Shape();
  const polar=(angle:number,r:number)=>new T.Vector2(Math.cos(angle)*r,Math.sin(angle)*r);
  const hole=(x:number,y:number,r:number)=>{
    const path=new T.Path();path.absarc(x,y,r,0,tau,true);profile.holes.push(path);
  };
  let radius=1;
  if(teeth){
    const pitch=teeth/2, pressure=Math.PI/9, base=pitch*Math.cos(pressure);
    const root=pitch-1.25, tip=pitch+1;
    const flank=(r:number)=>{
      const a=Math.acos(Math.min(1,base/r));
      return Math.PI/(2*teeth)+Math.tan(pressure)-pressure-(Math.tan(a)-a);
    };
    const points:T.Vector2[]=[];
    for(let i=0;i<teeth;i++){
      const center=(i+(teeth===24?.5:0))*tau/teeth;
      points.push(polar(center-flank(base),root));
      for(const sign of [-1,1]){
        for(let j=0;j<=12;j++){
          const r=base+(tip-base)*(sign<0?j:12-j)/12;
          points.push(polar(center+sign*flank(r),r));
        }
      }
      points.push(polar(center+flank(base),root));
    }
    profile.setFromPoints(points);radius=tip;
    hole(0,0,teeth===24?2.5:19/6);
    for(let i=0;i<6;i++){
      const p=polar(i*tau/6,root*.65);hole(p.x,p.y,root*.17);
    }
  }else{
    profile.absarc(0,0,1,0,tau,false);
    hole(0,0,.102);
    for(let i=0;i<8;i++){
      const a=i*tau/8+.063,b=(i+1)*tau/8-.063;
      const h=new T.Path();h.absarc(0,0,.85,b,a,true);h.absarc(0,0,.19,a,b,false);h.closePath();profile.holes.push(h);
    }
  }
  return new T.ExtrudeGeometry(profile,{depth:depth*radius,bevelEnabled:false,curveSegments:48}).center();
}
export function detailMesh(layer:Layer){
  const [x,y,z]=layer.geometry.size_mm.map(n=>n/1000);
  let g:T.BufferGeometry;
  switch(layer.detail){
    case 'gear24':case 'gear36':case 'wheel':
      g=wheel(layer.detail==='wheel'?0:Number(layer.detail.slice(4)),2*y/x);break;
    case 'rounded':return new RoundedBoxGeometry(x,z,y,5,.15*Math.min(x,y,z));
    case 'cone':g=new T.ConeGeometry(.5,1,96);break;
    case 'torus':g=new T.TorusGeometry(.4,.1,32,128).rotateX(Math.PI/2);break;
    case 'shaft-x':g=new T.CylinderGeometry(.5,.5,1,96).rotateZ(Math.PI/2);break;
    case 'shaft-y':g=new T.CylinderGeometry(.5,.5,1,96).rotateX(Math.PI/2);break;
    case 'vertical':g=new T.CylinderGeometry(.5,.5,1,96);break;
    case 'stack':g=new T.CylinderGeometry(.5,.32,1,96);break;
    case 'plume':{
      g=new T.CylinderGeometry(.5,.08,1,56,64);
      const p=g.getAttribute('position');
      for(let i=0;i<p.count;i++){
        const t=p.getY(i)+.5, a=p.getX(i),b=p.getZ(i);
        const swell=(1+.23*Math.sin(t*27+b*8)+.14*Math.cos(t*42+a*8))*Math.min(1,Math.sqrt(12*(1-t)));
        p.setXYZ(i,a*swell+.15*Math.sin(t*8)*t,t-.5,b*swell+.06*Math.sin(t*14)*t);
      }
      g.computeVertexNormals();break;
    }
    default:return;
  }
  g.computeBoundingBox();
  const size=g.boundingBox!.getSize(new T.Vector3());
  if(layer.detail==='gear24'||layer.detail==='gear36')return g.scale(x/(Number(layer.detail.slice(4))+2),z/(Number(layer.detail.slice(4))+2),y/size.z);
  return g.scale(x/size.x,z/size.y,y/size.z);
}
export async function saveArtifact(meshes:Map<string,T.Mesh>,snapshot:Snapshot,portable=false){
  const {GLTFExporter}=await import('three/addons/exporters/GLTFExporter.js');
  const scene=new T.Scene();
  scene.name='Nitro Build';
  for(const [id,mesh] of meshes){
    const node=mesh.clone();node.visible=true;node.name=id;
    node.userData=JSON.parse(JSON.stringify(snapshot.scene.objects[id]));
    scene.add(node);
  }
  const result=await new GLTFExporter().parseAsync(scene,{binary:true});
  if(!(result instanceof ArrayBuffer))throw Error('GLB export failed');
  const a=document.createElement('a');
  let blob=new Blob([result],{type:'model/gltf-binary'});
  if(portable){
    const template=await (await fetch('/inspector.html')).text();
    if(!template.includes('__NITRO_GLB__'))throw Error('Build the offline inspector before exporting HTML.');
    const encoded=await new Promise<string>((resolve,reject)=>{
      const reader=new FileReader();
      reader.onload=()=>resolve(String(reader.result).split(',')[1]);
      reader.onerror=()=>reject(reader.error);
      reader.readAsDataURL(blob);
    });
    blob=new Blob([template.replace('__NITRO_GLB__',encoded)],{type:'text/html'});
  }
  a.href=URL.createObjectURL(blob);
  a.download='nitro-'+snapshot.scene.revision+(portable?'.html':'.glb');a.click();
  setTimeout(()=>URL.revokeObjectURL(a.href),30000);
}
