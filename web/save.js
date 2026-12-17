// One worker owns the save and processes requests in order, including a lap
// written just before Continue or Download save.
let worker,
  next = 0,
  session;
const requests = new Map();
export function saveRequest(type, data) {
  if (!worker) {
    worker = new Worker(new URL('./save-worker.js', import.meta.url), {
      type: 'module',
      name: 'ReverseRally local save',
    });
    worker.onmessage = ({ data: { id, result, error, progress } }) => {
      if (progress) {
        document.querySelector('#loading small').textContent = progress;
        return;
      }
      const request = requests.get(id);
      requests.delete(id);
      if (error) request.reject(Error(error));
      else request.resolve(result);
    };
    worker.onerror = worker.onmessageerror = (event) => {
      const error = Error(event.message || 'Local save worker disconnected.');
      for (const request of requests.values()) request.reject(error);
      requests.clear();
      worker.terminate();
      worker = null;
    };
  }
  return new Promise((resolve, reject) => {
    const id = ++next;
    requests.set(id, { resolve, reject });
    worker.postMessage({ id, type, data }, data instanceof Uint8Array ? [data.buffer] : []);
  });
}
function report(error) {
  document.getElementById('error').textContent = 'Local save: ' + error.message;
}
window.beginLocalRace = (context, rules, meshes) => {
  session = crypto.randomUUID();
  saveRequest('begin', { session, context, rules, meshes: JSON.parse(meshes) }).catch(report);
};
window.saveLocalLap = (lap) => saveRequest('lap', { session, lap: JSON.parse(lap) }).catch(report);
export async function closeLocalRace() {
  if (session) await saveRequest('close');
  session = null;
}
export function bindSave() {
  const file = document.getElementById('save-file');
  document.getElementById('download-save').onclick = async () => {
    try {
      const bytes = await saveRequest('export');
      const url = URL.createObjectURL(new Blob([bytes], { type: 'application/vnd.sqlite3' }));
      const link = document.createElement('a');
      link.href = url;
      link.download = 'rr.sqlite';
      link.click();
      setTimeout(() => URL.revokeObjectURL(url), 30000);
    } catch (error) {
      report(error);
    }
  };
  document.getElementById('restore-save').onclick = () => file.click();
  file.onchange = async () => {
    const selected = file.files[0];
    file.value = '';
    if (!selected) return;
    try {
      if (selected.size > 256 * 1024 * 1024) throw Error('The save exceeds 256 MiB.');
      if (!confirm('Replace the local player, records and lap history with this save?')) return;
      await saveRequest('restore', new Uint8Array(await selected.arrayBuffer()));
      document.getElementById('notice').textContent = 'Local save restored.';
    } catch (error) {
      report(error);
    }
  };
}
