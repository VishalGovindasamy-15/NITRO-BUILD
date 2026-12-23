<script lang="ts">
  import { onMount } from 'svelte';
  import * as THREE from 'three';
  import { OrbitControls } from 'three/addons/controls/OrbitControls.js';
  import {TransformControls} from 'three/addons/controls/TransformControls.js';
  import {detailMesh,saveArtifact} from './artifact';
  import type { Snapshot } from './types';
  let {ondraw,moving=false,onmove,viewRequest=undefined,focus=undefined,snapshot=null,selected='top',onselect,onerror}: {ondraw:(s:Snapshot)=>void;moving?:boolean;onmove:(v:number[])=>void;viewRequest?:{name:string};focus?:{ids:string[]};snapshot?:Snapshot|null;selected?:string;onselect:(id:string)=>void;onerror:(message:string)=>void}=$props();
  let host: HTMLDivElement;
  let renderer=$state.raw<THREE.WebGLRenderer>();
  let world: THREE.Scene;
  let camera: THREE.PerspectiveCamera;
  let gizmo=$state.raw<TransformControls>();
  export async function download(portable=false){if(snapshot)await saveArtifact(meshes,snapshot,portable)}
  $effect(()=>{
    if(!gizmo)return;
    const target=moving&&snapshot?.scene.objects[selected]&&meshes.get(selected);
    if(target)gizmo.attach(target);else gizmo.detach();
    dirty=true;
  });
  let controls: OrbitControls;
  let selection: THREE.BoxHelper | undefined;
  const meshes=new Map<string,THREE.Mesh>();
  const geometries=new Map<string,THREE.BufferGeometry>();
  let lastFocus:typeof focus;
  let renderedRevision=-1;let dirty=true;
  let inside=false,cutaway=false;
  function setView(name:string){
    if(!controls)return;
    const box=new THREE.Box3();
    for(const [id,m] of meshes)if(name!=='selected'||selected===id)box.expandByObject(m);
    if(box.isEmpty())return;
    const center=box.getCenter(new THREE.Vector3());
    const size=box.getSize(new THREE.Vector3());
    const distance=Math.max(.02,size.length()*1.65/Math.min(camera.aspect,1));
    const vectors:Record<string,number[]>={bottom:[0,-1,.0001],top:[0,1,.0001],front:[0,0,1],back:[0,0,-1],left:[-1,0,0],right:[1,0,0]};
    inside=name==='inside';
    cutaway=name==='cutaway';
    controls.minDistance=.001;controls.maxDistance=Math.max(20,distance*5);
    camera.near=.001;camera.far=Math.max(100,distance*8);camera.updateProjectionMatrix();
    controls.target.copy(center);
    if(inside){
      camera.position.set(center.x,1.55,center.z+size.z*.18);
      controls.target.copy(camera.position).add(new THREE.Vector3(0,-.005,-.04));
    }else{
      camera.position.fromArray(vectors[name]??[.68,.56,1]).normalize().multiplyScalar(distance).add(center);
    }
    controls.update();dirty=true;
  }
  $effect(()=>{if(viewRequest)setView(viewRequest.name)});
  let pendingDraw:Snapshot|undefined;
  function sync(data:Snapshot) {
    if(!renderer || !world)return;
    const used=new Set<string>();
    for(const [id,layer] of Object.entries(data.scene.objects)){
      const key=layer.mesh_hash+(layer.detail??"");used.add(key);
      let geometry=geometries.get(key);
      if(!geometry){
        const asset=data.meshes[layer.mesh_hash];
        geometry=detailMesh(layer);if(!geometry){
        geometry=new THREE.BufferGeometry();
        geometry.setAttribute('position',new THREE.Float32BufferAttribute(asset.positions.flat(),3));
        geometry.setIndex(asset.indices);
        if(layer.geometry.recipe==='ellipsoid'){
          // Analytic surface gradients avoid faceting and seams at duplicated pole vertices.
          const [x,y,z]=layer.geometry.size_mm;
          const normals=asset.positions.flatMap(([a,b,c])=>new THREE.Vector3(a/(x*x),b/(z*z),c/(y*y)).normalize().toArray());
          geometry.setAttribute('normal',new THREE.Float32BufferAttribute(normals,3));
        }else geometry.computeVertexNormals();
        }
        geometries.set(key,geometry);
      }
      let mesh=meshes.get(id);
      if(!mesh){mesh=new THREE.Mesh(geometry,new THREE.MeshStandardMaterial({roughness:0.65,metalness:0.05,flatShading:true}));mesh.castShadow=true;mesh.receiveShadow=true;mesh.userData.id=id;world.add(mesh);meshes.set(id,mesh);}
      mesh.geometry=geometry;
      const material=mesh.material as THREE.MeshStandardMaterial;const metal=['metal','brass'].includes(layer.material);
      const glass=layer.material==='glass'||layer.rgba[3]<1;
      const flat=layer.geometry.recipe==='box'&&!layer.detail;
      if(material.flatShading!==flat||material.transparent!==glass)material.needsUpdate=true;
      material.flatShading=flat;material.transparent=glass;material.opacity=layer.rgba[3];material.depthWrite=!glass;
      material.side=glass?THREE.DoubleSide:THREE.FrontSide;mesh.castShadow=!glass;mesh.renderOrder=glass?1:0;
      material.metalness=metal ? .68 : .04;material.roughness=glass ? .09 : metal ? .25 : layer.material==='ceramic' ? .3 : .72;material.color.setRGB(layer.rgba[0],layer.rgba[1],layer.rgba[2]);
      const [x,y,z]=layer.transform;mesh.position.set(x/1000,z/1000,-y/1000);
    }
    for(const [id,mesh] of meshes){if(!data.scene.objects[id]){world.remove(mesh);(mesh.material as THREE.Material).dispose();meshes.delete(id);}}
    for(const [hash,geometry]of geometries){if(!used.has(hash)){geometry.dispose();geometries.delete(hash);}}
    if(focus&&lastFocus!==focus&&!inside){
      const box=new THREE.Box3();
      for(const id of focus.ids){const m=meshes.get(id);if(m)box.expandByObject(m);}
      if(!box.isEmpty()){
        const center=box.getCenter(new THREE.Vector3());
        const radius=box.getSize(new THREE.Vector3()).length()/2;
        const distance=radius*4.25/Math.min(1,camera.aspect);
        controls.minDistance=.001;
        controls.maxDistance=Math.max(10,distance*4);
        camera.near=Math.min(0.01,distance/100);camera.far=Math.max(100,distance*6);camera.updateProjectionMatrix();
        center.y-=radius*0.15;controls.target.copy(center);camera.position.set(0.68,0.56,1).normalize().multiplyScalar(distance).add(center);
        controls.update();lastFocus=focus;
      }
    }
    pendingDraw=data;renderedRevision=data.scene.revision;renderer.shadowMap.needsUpdate=true;dirty=true;highlight();
  }
  function highlight(){dirty=true;if(!world)return;if(selection){world.remove(selection);selection.geometry.dispose();(selection.material as THREE.Material).dispose();selection=undefined;}const mesh=meshes.get(selected);if(mesh){mesh.updateMatrixWorld();selection=new THREE.BoxHelper(mesh,0xd9f76e);world.add(selection);}}
  $effect(()=>{if(renderer && snapshot)sync(snapshot);});
  $effect(()=>{if(renderer && selected)highlight();});
  onMount(()=>{
    let frame=0;
    try{
      world=new THREE.Scene();world.background=new THREE.Color('#181d27');
      camera=new THREE.PerspectiveCamera(40,1,0.01,100);camera.position.set(2.4,1.9,2.4);
      renderer=new THREE.WebGLRenderer({antialias:true,alpha:false});renderer.setPixelRatio(Math.min(devicePixelRatio,2));renderer.shadowMap.enabled=true;renderer.shadowMap.autoUpdate=false;renderer.shadowMap.type=THREE.PCFSoftShadowMap;renderer.outputColorSpace=THREE.SRGBColorSpace;host.appendChild(renderer.domElement);renderer.domElement.setAttribute('aria-label','Interactive 3D viewport');
      controls=new OrbitControls(camera,renderer.domElement);controls.target.set(0,.4,0);controls.enableDamping=true;controls.minDistance=.4;controls.maxDistance=10;controls.maxPolarAngle=Math.PI;controls.zoomToCursor=true;controls.listenToKeyEvents(window);controls.addEventListener('change',()=>dirty=true);
      const drag=new TransformControls(camera,renderer.domElement);
      gizmo=drag;drag.setSize(.8);world.add(drag.getHelper());
      drag.addEventListener('change',()=>{dirty=true;selection?.update()});
      drag.addEventListener('dragging-changed',e=>{controls.enabled=!e.value});
      drag.addEventListener('mouseUp',()=>{
        const p=drag.object?.position;
        if(p&&snapshot){
          const next=[p.x,-p.z,p.y].map(n=>Math.round(n*1000000)/1000);
          const old=snapshot.scene.objects[selected]?.transform;
          if(old&&old.some((n,i)=>Math.abs(n-next[i])>.0005)){
            p.set(old[0]/1000,old[2]/1000,-old[1]/1000);onmove(next);
          }
        }
      });
      world.add(new THREE.HemisphereLight(0xf5f5ff,0x343541,2));const sun=new THREE.DirectionalLight(0xfff2d4,3);sun.position.set(3,6,2);sun.castShadow=true;sun.shadow.mapSize.set(1024,1024);sun.shadow.camera.left=-3;sun.shadow.camera.right=3;sun.shadow.camera.top=3;sun.shadow.camera.bottom=-3;sun.shadow.bias=-.0005;world.add(sun);
      const plane=new THREE.Mesh(new THREE.PlaneGeometry(30,30),new THREE.MeshStandardMaterial({color:0x1e2430,roughness:1}));plane.rotation.x=-Math.PI/2;plane.position.y=-.005;plane.receiveShadow=true;world.add(plane);const grid=new THREE.GridHelper(10,40,0x454e60,0x2c3443);grid.position.y=-.003;world.add(grid);
      let mobileView:boolean|undefined;const resize=()=>{if(!renderer)return;const {width,height}=host.getBoundingClientRect();const mobile=width<600;if(mobile!==mobileView){camera.position.set(mobile?4:2.4,mobile?2.9:1.9,mobile?4:2.4);mobileView=mobile;}renderer.setSize(width,height);camera.aspect=width/Math.max(height,1);camera.updateProjectionMatrix();dirty=true;};const observer=new ResizeObserver(resize);observer.observe(host);resize();
      const raycaster=new THREE.Raycaster();let pointer=[0,0];
      const down=(e:PointerEvent)=>{pointer=[e.clientX,e.clientY];};
      const up=(e:PointerEvent)=>{if(drag.axis||Math.hypot(e.clientX-pointer[0],e.clientY-pointer[1])>5)return;const rect=host.getBoundingClientRect();raycaster.setFromCamera(new THREE.Vector2((e.clientX-rect.left)/rect.width*2-1,-(e.clientY-rect.top)/rect.height*2+1),camera);const hit=raycaster.intersectObjects([...meshes.values()].filter(m=>m.visible))[0];if(hit)onselect(hit.object.userData.id);};
      renderer.domElement.addEventListener('pointerdown',down);renderer.domElement.addEventListener('pointerup',up);
      window.nitroTrace={frames:[],edits:[],revision:-1,geometryCount:0,camera:[],target:[]};let last=performance.now();
      function walk(e:KeyboardEvent){
        if(!inside||e.ctrlKey||e.metaKey||e.target instanceof HTMLInputElement||e.target instanceof HTMLSelectElement||e.target instanceof HTMLTextAreaElement)return;
        const v=camera.getWorldDirection(new THREE.Vector3());
        const r=new THREE.Vector3().crossVectors(v,camera.up).normalize();
        const step:Record<string,THREE.Vector3>={w:v,s:v.clone().negate(),d:r,a:r.clone().negate(),q:new THREE.Vector3(0,-1,0),e:new THREE.Vector3(0,1,0)};
        const delta=step[e.key.toLowerCase()];if(!delta)return;
        delta.multiplyScalar(e.shiftKey ? .3 : .09);camera.position.add(delta);controls.target.add(delta);controls.update();dirty=true;
      }
      window.addEventListener('keydown',walk);
      const render=(now:number)=>{if(!renderer)return;controls.update();plane.visible=grid.visible=camera.position.y>0&&!meshes.has("floor");if(dirty){
        for(const [id,m] of meshes){
          const side=/^(?:wall|window|sill|lintel)_(north|south|east|west)(?:_|$)/.exec(id)?.[1];
          const visible=!cutaway||!side||!(side==='north'&&camera.position.z<m.position.z||side==='south'&&camera.position.z>m.position.z||side==='west'&&camera.position.x<m.position.x||side==='east'&&camera.position.x>m.position.x);
          if(m.visible!==visible){m.visible=visible;renderer.shadowMap.needsUpdate=true;}
        }
        if(selection)selection.visible=meshes.get(selected)?.visible??false;
        renderer.render(world,camera);dirty=false;if(pendingDraw){ondraw(pendingDraw);pendingDraw=undefined;}}const trace=window.nitroTrace;if(now>last)trace.frames.push(now-last);if(trace.frames.length>3000)trace.frames.shift();last=now;trace.geometryCount=renderer.info.memory.geometries;trace.camera=camera.position.toArray();trace.target=controls.target.toArray();if(trace.revision!==renderedRevision){trace.revision=renderedRevision;renderer.domElement.dataset.renderedRevision=String(renderedRevision);if(trace.pending!==undefined){const start=trace.pending;delete trace.pending;requestAnimationFrame(()=>trace.edits.push(performance.now()-start));}}frame=requestAnimationFrame(render);};frame=requestAnimationFrame(render);
      if(snapshot)sync(snapshot);
      return()=>{window.removeEventListener('keydown',walk);cancelAnimationFrame(frame);observer.disconnect();drag.dispose();controls.dispose();for(const mesh of meshes.values())(mesh.material as THREE.Material).dispose();for(const g of geometries.values())g.dispose();if(selection){selection.geometry.dispose();(selection.material as THREE.Material).dispose();}plane.geometry.dispose();(plane.material as THREE.Material).dispose();grid.geometry.dispose();(grid.material as THREE.Material).dispose();renderer?.dispose();renderer?.domElement.remove();};
    }catch(error){onerror(String(error));}
  });
</script>
<div class="viewport" bind:this={host}></div>
<style>.viewport{position:absolute;inset:0;touch-action:none;overflow:hidden}.viewport :global(canvas){display:block;width:100%;height:100%}</style>
