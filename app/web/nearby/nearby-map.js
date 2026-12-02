(() => {
  const base = 'https://cdn.jsdelivr.net/npm/maplibre-gl@5.24.1/dist/maplibre-gl';
  const distances = [0, 300, 600, 1000];
  const empty = {type: 'FeatureCollection', features: []};

  function loadMapLibre() {
    const script = document.createElement('script');
    script.src = `${base}.js`;
    script.integrity = 'sha384-nXMl9YiLoSG5KBPTFgvxVuIqQQcqIvo0bFrvoEaGJC6r7IibIzF1S36Zbf/sKBtL';
    const style = document.createElement('link');
    style.rel = 'stylesheet';
    style.href = `${base}.css`;
    style.integrity = 'sha384-uTttxo/aOKbdE5RlD/SPzSDoDmNvGlUYPjONi2MN/b7c9HPSvW07OIuyP7uL6jxK';
    return Promise.all([script, style].map(element => new Promise((resolve, reject) => {
      const timeout = setTimeout(() => reject(new Error('MapLibre load timed out')), 8000);
      element.crossOrigin = 'anonymous';
      element.onload = () => {
        clearTimeout(timeout);
        resolve();
      };
      element.onerror = () => {
        clearTimeout(timeout);
        reject(new Error('MapLibre failed to load'));
      };
      document.head.append(element);
    }))).catch(error => {
      script.remove();
      style.remove();
      throw error;
    });
  }

  // Keep longitudes continuous around the center, including at the date line.
  function destination([longitude, latitude], distance, bearing) {
    const radians = Math.PI / 180;
    const lat = latitude * radians;
    const angle = bearing * radians;
    const arc = distance / 6371000;
    const nextLat = Math.asin(
      Math.sin(lat) * Math.cos(arc) + Math.cos(lat) * Math.sin(arc) * Math.cos(angle),
    );
    const deltaLng = Math.atan2(
      Math.sin(angle) * Math.sin(arc) * Math.cos(lat),
      Math.cos(arc) - Math.sin(lat) * Math.sin(nextLat),
    );
    return [longitude + deltaLng / radians, nextLat / radians];
  }

  function arc(center, distance, start, end, segments) {
    return Array.from({length: segments + 1}, (_, index) =>
      destination(center, distance, start + (end - start) * index / segments),
    );
  }

  function feature(type, coordinates, properties = {}) {
    return {type: 'Feature', properties, geometry: {type, coordinates}};
  }

  function mountMap(host, onReady, onFailure, onSelect) {
    let map, data, ready = false, disposed = false, initializing = false;
    const badges = new Map();
    const own = document.createElement('span');
    own.className = 'gm-nearby-self';
    own.textContent = '나';
    own.title = '내 대략적인 위치';
    let selfMarker;

    function nearbyBounds() {
      const bounds = new maplibregl.LngLatBounds();
      for (const point of arc(data.center, 1000, 0, 360, 48)) bounds.extend(point);
      return bounds;
    }

    function render() {
      const {center, groups, selected} = data;
      const features = distances.slice(1).map(distance =>
        feature('LineString', arc(center, distance, 0, 360, 72)),
      );
      const currentKeys = new Set();
      for (const group of groups) {
        const [inner, outer] = distances.slice(group.band, group.band + 2);
        const bearing = group.direction * 45;
        const outline = arc(center, outer, bearing - 22.5, bearing + 22.5, 9);
        outline.push(...(inner
          ? arc(center, inner, bearing + 22.5, bearing - 22.5, 9)
          : [center]));
        outline.push(outline[0]);
        const isSelected = group.key === selected;
        features.push(feature('Polygon', [outline.reverse()], {
          key: group.key, band: group.band, selected: isSelected,
        }));

        currentKeys.add(group.key);
        // Leave room around the user's own badge in the innermost ring.
        const labelDistance = inner ? (inner + outer) / 2 : outer * 0.88;
        const labelPosition = destination(center, labelDistance, bearing);
        let badge = badges.get(group.key);
        if (!badge) {
          const button = document.createElement('button');
          button.type = 'button';
          button.className = 'gm-nearby-group';
          button.addEventListener('click', () => onSelect(group.key));
          const marker = new maplibregl.Marker({element: button}).setLngLat(labelPosition).addTo(map);
          badge = {button, marker};
          badges.set(group.key, badge);
        } else {
          badge.marker.setLngLat(labelPosition);
        }
        badge.button.textContent = `${group.count}명`;
        badge.button.title = group.label;
        badge.button.setAttribute('aria-label', group.label);
        badge.button.setAttribute('aria-pressed', String(isSelected));
      }
      for (const [key, badge] of badges) {
        if (currentKeys.has(key)) continue;
        badge.marker.remove();
        badges.delete(key);
      }
      selfMarker.setLngLat(center);
      map.getSource('ranges').setData({type: 'FeatureCollection', features});
    }

    function dispose() {
      if (disposed) return;
      disposed = true;
      resize.disconnect();
      clearTimeout(timeout);
      map?.remove();
      badges.clear();
      data = undefined;
    }

    function fail() {
      if (disposed) return;
      dispose();
      onFailure();
    }

    async function create() {
      initializing = true;
      try {
        await loadMapLibre();
        if (disposed) return;
        map = new maplibregl.Map({
          container: host,
          bounds: nearbyBounds(),
          fitBoundsOptions: {padding: 32},
          minZoom: 10,
          maxZoom: 16,
          maxPitch: 0,
          dragRotate: false,
          touchPitch: false,
          scrollZoom: false,
          cooperativeGestures: true,
          attributionControl: false,
          style: {
            version: 8,
            sources: {
              basemap: {
                type: 'raster',
                tiles: ['https://tile.openstreetmap.org/{z}/{x}/{y}.png'],
                tileSize: 256,
                maxzoom: 16,
                attribution: '<a href="https://www.openstreetmap.org/copyright" target="_blank" rel="noopener">© OpenStreetMap contributors</a>',
              },
            },
            layers: [{id: 'basemap', type: 'raster', source: 'basemap'}],
          },
        });
        map.touchZoomRotate.disableRotation();
        map.keyboard.disableRotation();
        map.addControl(new maplibregl.AttributionControl({compact: false}));
        map.addControl(new maplibregl.NavigationControl({showCompass: false}), 'top-right');
        const centerButton = document.createElement('button');
        centerButton.type = 'button';
        centerButton.textContent = '내 위치로';
        centerButton.className = 'gm-nearby-recenter';
        centerButton.addEventListener('click', () =>
          map.fitBounds(nearbyBounds(), {padding: 32, duration: 0}),
        );
        host.append(centerButton);
        map.on('webglcontextlost', fail);
        map.on('error', event => {
          if (!ready || (event.sourceId === 'basemap' && [401, 403, 429].includes(event.error?.status))) {
            // Avoid removing the map from inside a MapLibre event dispatch.
            queueMicrotask(fail);
          }
        });
        map.once('load', () => {
          if (disposed) return;
          map.addSource('ranges', {type: 'geojson', data: empty});
          map.addLayer({
            id: 'areas', type: 'fill', source: 'ranges',
            filter: ['==', ['geometry-type'], 'Polygon'],
            paint: {
              'fill-color': ['match', ['get', 'band'], 0, '#408d76', 1, '#4383af', '#b9744b'],
              'fill-opacity': ['case', ['get', 'selected'], 0.46, 0.27],
              'fill-outline-color': '#456776',
            },
          });
          map.addLayer({
            id: 'rings', type: 'line', source: 'ranges',
            filter: ['==', ['geometry-type'], 'LineString'],
            paint: {'line-color': '#456776', 'line-width': 1.5, 'line-dasharray': [2, 2]},
          });
          map.on('click', 'areas', event => {
            if (event.originalEvent.target.closest('.gm-nearby-group')) return;
            const key = event.features?.[0]?.properties.key;
            if (key) onSelect(key);
          });
          selfMarker = new maplibregl.Marker({element: own}).setLngLat(data.center).addTo(map);
          render();
          map.once('idle', () => {
            if (disposed) return;
            ready = true;
            clearTimeout(timeout);
            onReady();
          });
        });
      } catch (_) {
        fail();
      }
    }

    function startIfVisible() {
      if (!initializing && data && host.clientWidth && host.clientHeight) void create();
    }

    const resize = new ResizeObserver(() => {
      if (map) map.resize();
      else startIfVisible();
    });
    const timeout = setTimeout(fail, 12000);
    resize.observe(host);
    return {
      update(json) {
        if (disposed) return;
        data = JSON.parse(json);
        if (selfMarker) render();
        else startIfVisible();
      },
      dispose,
    };
  }

  const origin = window.location.origin;
  const send = type => window.parent.postMessage(`nearby-map:${type}`, origin);
  const controller = mountMap(
    document.getElementById('map'),
    () => send('ready'),
    () => send('failed'),
    key => send(`selected:${key}`),
  );
  window.addEventListener('message', event => {
    if (event.origin === origin && event.source === window.parent && typeof event.data === 'string') {
      controller.update(event.data);
    }
  });
  window.addEventListener('pagehide', controller.dispose, {once: true});
  send('initialized');
})();
