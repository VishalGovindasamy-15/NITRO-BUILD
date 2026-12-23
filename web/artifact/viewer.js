import * as T from 'three';
import {GLTFLoader} from 'three/addons/loaders/GLTFLoader.js';
import {OrbitControls} from 'three/addons/controls/OrbitControls.js';
import {RoomEnvironment} from 'three/addons/environments/RoomEnvironment.js';
const $=s=>document.querySelector(s);
const data=Uint8Array.from(atob($('#data').textContent),c=>c.charCodeAt(0));
const renderer=new T.WebGLRenderer({alpha:true,antialias:true});
document.body.append(renderer.domElement);
renderer.toneMapping=T.ACESFilmicToneMapping;renderer.toneMappingExposure=.83;
renderer.setPixelRatio(Math.min(2,devicePixelRatio));
const camera=new T.PerspectiveCamera(35,1,.001,1000);
const controls=new OrbitControls(camera,renderer.domElement);
new GLTFLoader().parse(data.buffer,'',({scene:model})=>{
  const scene=new T.Scene();scene.add(...model.children.slice());
  const env=new T.PMREMGenerator(renderer), room=new RoomEnvironment();
  scene.environmentIntensity=.52;scene.environment=env.fromScene(room,.04).texture;room.dispose();env.dispose();
  scene.add(new T.HemisphereLight(0xe9f3ff,0xc7a697,1.25));const sun=new T.DirectionalLight(0xffeed9,2);sun.position.set(3,5,4);scene.add(sun);
  const bounds=new T.Box3().setFromObject(scene), center=bounds.getCenter(new T.Vector3());
  const size=bounds.getSize(new T.Vector3()).length();
  const meshes=scene.children.filter(m=>m.isMesh);
  const starts=meshes.map(m=>m.position.clone());
  const render=()=>renderer.render(scene,camera);
  const fit=()=>{
    const distance=size*(1.56+Number($('input').value)*.016)/Math.min(1,camera.aspect);
    controls.target.copy(center);
    camera.position.set(.45,.28,1).normalize().multiplyScalar(distance).add(center);
    camera.near=size*.0001;camera.far=distance*80;camera.updateProjectionMatrix();controls.update();render();
  };
  const resize=()=>{renderer.setSize(innerWidth,innerHeight);camera.aspect=innerWidth/innerHeight;fit()};
  addEventListener('resize',resize);controls.addEventListener('change',render);
  meshes.forEach((m,i)=>$('select').add(new Option(m.name.replaceAll('_',' '),String(i))));
  const outline=new T.BoxHelper(meshes[0],0xd9f672);scene.add(outline);
  const inspect=()=>{
    const index=$('select').value;
    outline.visible=index!=='';
    if(index==='')$('#info').textContent=meshes.length+' editable source layers · Drag to orbit · Scroll to zoom';
    else{
      const m=meshes[Number(index)],l=m.userData;
      outline.setFromObject(m);
      $('#info').textContent=[l.purpose,l.material,l.geometry?.size_mm?.join(' × ')+' mm'].join('  ·  ');
    }
    render();
  };
  $('select').onchange=inspect;
  $('input').oninput=()=>{
    meshes.forEach((m,i)=>m.position.copy(starts[i]).sub(center).multiplyScalar(1+Number($('input').value)*.012).add(center));
    fit();inspect();
  };
  $('button').onclick=()=>{$('select').value='';$('input').value=0;$('input').oninput()};
  let start;
  renderer.domElement.onpointerdown=e=>start=[e.clientX,e.clientY];
  renderer.domElement.onpointerup=e=>{
    if(!start||Math.hypot(e.clientX-start[0],e.clientY-start[1])>4)return;
    const ray=new T.Raycaster();ray.setFromCamera(new T.Vector2(2*e.clientX/innerWidth-1,1-2*e.clientY/innerHeight),camera);
    const hit=ray.intersectObjects(meshes)[0];
    $('select').value=hit?String(meshes.indexOf(hit.object)):'';inspect();
  };
  resize();inspect();
},()=>$('#info').textContent='Could not open this GLB');
