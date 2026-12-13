// three.js scene for one STL part. Draws only when something changes, so an
// open notebook with a model in it doesn't keep the GPU busy.

import {
  AmbientLight,
  Box3,
  Color,
  DirectionalLight,
  EdgesGeometry,
  LineBasicMaterial,
  LineSegments,
  Mesh,
  MeshStandardMaterial,
  OrthographicCamera,
  Scene,
  Vector3,
  WebGLRenderer,
} from "three";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import { STLLoader } from "three/examples/jsm/loaders/STLLoader.js";

export interface ModelView {
  size: number[];
  triangles: number;
  style(s: { background: string; part: string; edge: string; wire: boolean }): void;
  reset(): void;
  dispose(): void;
}

export function showModel(host: HTMLElement, stl: ArrayBuffer): ModelView {
  const geometry = new STLLoader().parse(stl);
  const points = geometry.getAttribute("position");
  if (!points?.count) throw new Error("the file has no triangles");
  geometry.computeVertexNormals();
  const box = new Box3().setFromObject(new Mesh(geometry));
  const size = box.getSize(new Vector3());
  const centre = box.getCenter(new Vector3());
  geometry.translate(-centre.x, -centre.y, -centre.z);
  const radius = size.length() / 2 || 1;

  const renderer = new WebGLRenderer({ antialias: true });
  renderer.setPixelRatio(window.devicePixelRatio);
  host.replaceChildren(renderer.domElement);

  const scene = new Scene();
  // An orthographic camera, as in an engineering drawing: no perspective.
  const camera = new OrthographicCamera(-1, 1, 1, -1, -radius * 10, radius * 10);
  camera.up.set(0, 0, 1);
  const light = new DirectionalLight(0xffffff, 2.2);
  scene.add(new AmbientLight(0xffffff, 1.1), light, camera);
  const part = new MeshStandardMaterial({ roughness: 0.85, metalness: 0, flatShading: true });
  const ink = new LineBasicMaterial();
  const edges = new LineSegments(new EdgesGeometry(geometry, 25), ink);
  scene.add(new Mesh(geometry, part), edges);

  let queued = 0;
  const draw = () => {
    queued ||= requestAnimationFrame(() => {
      queued = 0;
      light.position.copy(camera.position).add(new Vector3(0, 0, radius * 0.6));
      renderer.render(scene, camera);
    });
  };

  const controls = new OrbitControls(camera, renderer.domElement);
  controls.enableDamping = false;
  controls.addEventListener("change", draw);
  // A plain wheel keeps scrolling the notebook; Ctrl+wheel zooms the part.
  const wheel = (e: WheelEvent) => {
    if (!e.ctrlKey) e.stopImmediatePropagation();
  };
  host.addEventListener("wheel", wheel, { capture: true });

  const reset = () => {
    camera.position.set(1, -1.4, 0.9).normalize().multiplyScalar(radius * 3);
    camera.zoom = 1;
    camera.updateProjectionMatrix();
    controls.target.set(0, 0, 0);
    controls.update();
    draw();
  };
  const fit = () => {
    const [w, h] = [host.clientWidth, host.clientHeight];
    if (!w || !h) return;
    renderer.setSize(w, h);
    const half = radius * 1.1;
    const aspect = w / h;
    camera.left = -half * Math.max(aspect, 1);
    camera.right = half * Math.max(aspect, 1);
    camera.top = half / Math.min(aspect, 1);
    camera.bottom = -half / Math.min(aspect, 1);
    camera.updateProjectionMatrix();
    draw();
  };
  const watch = new ResizeObserver(fit);
  watch.observe(host);
  fit();
  reset();

  return {
    size: [size.x, size.y, size.z],
    triangles: points.count / 3,
    style(s) {
      scene.background = new Color(s.background);
      part.color.set(s.part);
      ink.color.set(s.edge);
      edges.visible = s.wire;
      draw();
    },
    reset,
    dispose() {
      cancelAnimationFrame(queued);
      watch.disconnect();
      host.removeEventListener("wheel", wheel, { capture: true });
      controls.dispose();
      geometry.dispose();
      edges.geometry.dispose();
      part.dispose();
      ink.dispose();
      renderer.dispose();
      renderer.forceContextLoss(); // browsers allow only ~16 WebGL contexts
      host.replaceChildren();
    },
  };
}
