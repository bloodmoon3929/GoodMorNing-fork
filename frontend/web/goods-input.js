(() => {
  const libraries = new Map();

  function load(url, integrity) {
    if (libraries.has(url)) return libraries.get(url);
    const script = document.createElement('script');
    script.src = url;
    script.integrity = integrity;
    script.crossOrigin = 'anonymous';
    const result = new Promise((resolve, reject) => {
      const fail = () => {
        clearTimeout(timeout);
        script.remove();
        libraries.delete(url);
        reject(new Error('Library unavailable'));
      };
      const timeout = setTimeout(fail, 10000);
      script.onload = () => {
        clearTimeout(timeout);
        resolve();
      };
      script.onerror = fail;
      document.head.append(script);
    });
    libraries.set(url, result);
    return result;
  }

  function takePhoto() {
    return new Promise(resolve => {
      const input = document.createElement('input');
      input.type = 'file';
      input.accept = 'image/*';
      input.capture = 'environment';
      input.hidden = true;
      const done = () => {
        const photo = input.files?.[0] ?? null;
        input.remove();
        resolve(photo);
      };
      input.addEventListener('change', done, {once: true});
      input.addEventListener('cancel', done, {once: true});
      document.body.append(input);
      input.click();
    });
  }

  window.readGoodmorningBarcode = async () => {
    const photo = await takePhoto();
    if (!photo) return null;
    await load(
      'https://cdn.jsdelivr.net/npm/@zxing/browser@0.1.5/umd/zxing-browser.min.js',
      'sha384-ylLhng89kD62+PVK1cjm4rAYg69zDlGrbbSfAE2Eb8Xqf8RoAQCMcRoUXZh7pAPC',
    );
    const url = URL.createObjectURL(photo);
    try {
      const reader = new ZXingBrowser.BrowserMultiFormatOneDReader();
      const result = await reader.decodeFromImageUrl(url);
      return result.getText();
    } finally {
      URL.revokeObjectURL(url);
    }
  };

  window.readGoodmorningPackageText = async () => {
    const photo = await takePhoto();
    if (!photo) return null;
    await load(
      'https://cdn.jsdelivr.net/npm/tesseract.js@6.0.1/dist/tesseract.min.js',
      'sha384-r1ru3tcf6FhnCFR4B7pIFG+BhFF9LlFtz/P1y4pblWn3AGs9y3lBx5SKLNf4+rED',
    );
    const image = await createImageBitmap(photo);
    const scale = Math.min(1, 1600 / Math.max(image.width, image.height));
    const canvas = document.createElement('canvas');
    canvas.width = Math.max(1, Math.round(image.width * scale));
    canvas.height = Math.max(1, Math.round(image.height * scale));
    canvas.getContext('2d').drawImage(image, 0, 0, canvas.width, canvas.height);
    image.close();

    const worker = await Tesseract.createWorker(['kor', 'jpn', 'eng'], 1, {
      workerPath: 'https://cdn.jsdelivr.net/npm/tesseract.js@6.0.1/dist/worker.min.js',
      corePath: 'https://cdn.jsdelivr.net/npm/tesseract.js-core@6.0.0',
    });
    try {
      const {data} = await worker.recognize(canvas);
      return data.text.trim();
    } finally {
      await worker.terminate();
    }
  };
})();
