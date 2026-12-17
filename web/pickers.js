import { saveRequest } from './save.js';
// Car and track pickers read the bundled catalog. Preview work stays off the UI thread.
const el = (id) => document.getElementById(id);
const carId = (car) => car.path + '#' + car.index;
const cached = new Map();
let worker;
function thumbnail(car, slot, record) {
  const hd = el('hd').checked,
    textures = el('textures').checked;
  const key = record
    ? JSON.stringify([record.car_mesh_hex, record.colors])
    : JSON.stringify([carId(car), slot, hd, textures]);
  if (!worker) {
    worker = new Worker(new URL('./worker.js', import.meta.url), { type: 'module' });
    worker.onmessage = ({ data }) => {
      const entry = cached.get(data.preview);
      if (data.error) {
        entry.reject(Error(data.error));
        cached.delete(data.preview);
      } else entry.resolve(URL.createObjectURL(data.image));
    };
    worker.onerror = (event) => {
      for (const entry of cached.values()) entry.reject(Error(event.message));
      cached.clear();
      worker.terminate();
      worker = null;
    };
  }
  if (!cached.has(key)) {
    let resolve, reject;
    const promise = new Promise((yes, no) => {
      resolve = yes;
      reject = no;
    });
    cached.set(key, { promise, resolve, reject });
    worker.postMessage({ preview: key, record, path: car?.path, index: car?.index, slot, hd, textures });
  }
  return cached.get(key).promise;
}
export function recordImage(record) {
  const image = document.createElement('img');
  image.alt = record.car_name || 'Record car';
  image.hidden = true;
  image.className = 'record-car';
  thumbnail(null, 0, record)
    .then((src) => {
      image.src = src;
      image.hidden = false;
    })
    .catch(() => {});
  return image;
}
export function showThumb(img, car, slot) {
  const token = (img.dataset.request = JSON.stringify([
    carId(car),
    slot,
    el('hd').checked,
    el('textures').checked,
  ]));
  thumbnail(car, slot)
    .then((src) => {
      if (img.dataset.request === token) img.src = src;
    })
    .catch((error) => {
      if (img.dataset.request === token) {
        img.removeAttribute('src');
        img.alt = 'Preview unavailable';
        img.title = error.message;
      }
    });
}

export function initPickers(catalog, showPage, selectCar) {
  let slot = 0,
    choose,
    returnPage;
  el('pick-cancel').onclick = () => showPage(returnPage);
  const packs = [...new Set(catalog.cars.map((c) => c.group))];
  for (const pack of packs) el('pick-pack').add(new Option(pack, pack));
  const selected = () => catalog.cars.find((c) => carId(c) === el('pick-cars').value);
  function details() {
    const car = selected();
    el('pick-name').textContent = car.name;
    showThumb(el('pick-preview'), car, slot);
    const stats = el('pick-stats');
    stats.replaceChildren();
    for (const [key, label] of [
      ['top_speed', 'Top speed'],
      ['acceleration', 'Acceleration'],
      ['mass', 'Mass'],
      ['tarmac_cornering', 'Tarmac cornering'],
      ['offroad_cornering', 'Off-road cornering'],
    ]) {
      if (car.stats?.[key] == null) continue;
      const line = document.createElement('div');
      line.textContent = label + '   ' + Math.round(car.stats[key]);
      stats.append(line);
    }
  }
  function list(car) {
    const select = el('pick-cars');
    select.replaceChildren();
    for (const entry of catalog.cars.filter((c) => c.group === el('pick-pack').value))
      select.add(new Option(entry.name, carId(entry)));
    select.value = car ? carId(car) : select.options[0].value;
    details();
  }
  el('pick-pack').onchange = () => list();
  el('pick-cars').onchange = details;
  el('pick-choose').onclick = () => {
    choose(slot, selected());
    showPage(returnPage);
  };
  el('pick-cars').ondblclick = () => el('pick-choose').click();
  let infoRequest = 0;
  el('track-details').onclick = async () => {
    const request = ++infoRequest;
    const track = catalog.tracks.find((t) => t.path === el('track').value);
    if (!track) return;
    el('course-name').textContent = track.name;
    el('course-info').textContent = [track.author, track.meters + ' m', track.grid_slots + ' grid slots']
      .filter(Boolean)
      .join(' · ');
    const canvas = el('route'),
      g = canvas.getContext('2d');
    g.clearRect(0, 0, canvas.width, canvas.height);
    if (track.route.length) {
      const xs = track.route.map((p) => p[0]),
        ys = track.route.map((p) => p[1]);
      const x = Math.min(...xs),
        y = Math.min(...ys),
        w = Math.max(...xs) - x,
        h = Math.max(...ys) - y;
      const scale = Math.min(720 / Math.max(1, w), 400 / Math.max(1, h));
      g.beginPath();
      track.route.forEach(([u, v], i) => {
        const px = (canvas.width - w * scale) / 2 + (u - x) * scale,
          py = (canvas.height + h * scale) / 2 - (v - y) * scale;
        if (i) g.lineTo(px, py);
        else g.moveTo(px, py);
      });
      g.closePath();
      g.lineJoin = 'round';
      g.lineWidth = 8;
      g.strokeStyle = '#006c96';
      g.stroke();
    }
    const reverse = el('reverse').checked;
    const records = el('course-records');
    records.hidden = !(reverse || track.gr2);
    showPage('track-info');
    if (records.hidden) return;
    const list = records.querySelector('ol');
    list.textContent = 'Loading…';
    try {
      const course = reverse ? track.reverse_course : track.course;
      if (!course) throw Error('Course unavailable.');
      const { slots } = await saveRequest('records', [course, reverse]);
      if (request !== infoRequest) return;
      list.replaceChildren(
        ...slots.filter(Boolean).map((r) => {
          const item = document.createElement('li');
          item.textContent = (r.centiseconds / 100).toFixed(2) + ' s · ' + r.driver;
          const detail = document.createElement('small');
          detail.textContent = [r.car_name, r.date].filter(Boolean).join(' · ');
          item.append(detail);
          return item;
        })
      );
      if (!list.childElementCount) list.textContent = 'No record yet';
      if (slots[0]?.car_mesh_hex) list.firstChild.prepend(recordImage(slots[0]));
    } catch (error) {
      if (request === infoRequest) list.textContent = 'Records unavailable. ' + error.message;
    }
  };
  return (driver, car, onChoose = selectCar, back = 'setup') => {
    choose = onChoose;
    returnPage = back;
    slot = driver;
    el('pick-pack').value = car.group;
    list(car);
    showPage('car-picker');
    el('pick-cars').focus();
  };
}
