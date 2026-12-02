// Hide the prototype placeholders before hydration; reveal saved positions once.
let diaryEntryFinished = false;
let diaryEntryPreview = null;
const diaryEntryPhotos = new Map(), diaryEntryUrls = new Set();
function clearDiaryEntryPreview() {
  diaryEntryPreview?.remove();
  diaryEntryPreview = null;
  diaryEntryPhotos.clear();
  for (const url of diaryEntryUrls) URL.revokeObjectURL(url);
  diaryEntryUrls.clear();
}
if (demo) window.addEventListener('pagehide', clearDiaryEntryPreview, {once: true});

// Use saved geometry before downloading attachments. Never invent photo positions.
function previewDiaryLayout(post) {
  if (!demo || diaryEntryFinished || post?.diaryLayoutVersion !== diaryLayoutVersion ||
      !Array.isArray(post.diaryLayout) || post.diaryLayout.length < stories.length) return;
  clearDiaryEntryPreview();
  const plane = document.createElement('div');
  plane.className = 'diary gm-entry-preview';
  plane.setAttribute('aria-hidden', 'true');
  for (const {photo, index} of diaryPhotoStack(post.diaryLayout)) {
    // Uploaded photos have opaque file references; no URLs from metadata are fetched.
    if (!photo.file?.__gmFile && !photo.file?.__gmAsset) continue;
    if (![photo.x, photo.y, photo.size ?? 68, photo.rotation ?? 0].every(Number.isFinite)) continue;
    const card = document.createElement('figure');
    card.className = 'gm-entry-placeholder';
    card.style.left = `${photo.x}%`;
    card.style.top = `${photo.y}%`;
    card.style.width = `${photo.size ?? 68}%`;
    card.style.setProperty('--placement-angle', `${photo.rotation ?? 0}deg`);
    card.style.setProperty('--photo-tilt', diaryCards[index]
      ? getComputedStyle(diaryCards[index]).getPropertyValue('--photo-tilt') || '0deg' : '0deg');
    const image = document.createElement('img');
    image.alt = '';
    const caption = document.createElement('figcaption');
    caption.textContent = photo.caption ?? '';
    card.append(image, caption);
    plane.append(card);
    const key = JSON.stringify(photo.file);
    if (!diaryEntryPhotos.has(key)) diaryEntryPhotos.set(key, []);
    diaryEntryPhotos.get(key).push({card, image});
  }
  if (!diaryEntryPhotos.size) return;
  diaryEntryPreview = plane;
  document.documentElement.setAttribute("data-gm-diary-previewed", "");
  elements.post.querySelector('.diary-content-plane').append(plane);
}

function previewDiaryResource(ref, file) {
  const slots = diaryEntryPhotos.get(JSON.stringify(ref));
  if (!slots || diaryEntryFinished) return;
  const url = URL.createObjectURL(file);
  diaryEntryUrls.add(url);
  for (const {card, image} of slots) {
    image.src = url;
    // Each image replaces its own skeleton without waiting for the largest model.
    void image.decode().then(() => {
      if (card.isConnected) card.classList.add('gm-entry-photo-ready');
    }).catch(() => {});
  }
}
const diaryEntryStatus = demo ? document.createElement('div') : null;
if (diaryEntryStatus) {
  diaryEntryStatus.className = 'gm-diary-entry-status';
  diaryEntryStatus.setAttribute('role', 'status');
  diaryEntryStatus.setAttribute('aria-live', 'polite');
  diaryEntryStatus.textContent = '다이어리를 불러오고 있어요';
  elements.post.append(diaryEntryStatus);
  elements.post.setAttribute('aria-busy', 'true');
}

async function revealDiaryEntry(failed = false) {
  if (!demo || diaryEntryFinished) return;
  diaryEntryFinished = true;
  const root = document.documentElement;
  if (failed) {
    clearDiaryEntryPreview();
    // Never present bundled sample photos as the user's saved diary on failure.
    root.setAttribute('data-gm-diary-entry', 'error');
    diaryEntryStatus.textContent = '다이어리를 불러오지 못했어요. 다시 열어 주세요.';
    elements.post.setAttribute('aria-busy', 'false');
    return;
  }
  const images = [...diary.querySelectorAll('figure:not([hidden]):not(.blank-diary-card) img'),
    ...elements.layers.querySelectorAll('img')];
  const pending = images.filter(image => image.getAttribute('src'))
    .map(image => image.decode());
  if (document.fonts) pending.push(document.fonts.load('16px NanumGgocNaeEum'));
  let timeout;
  try {
    // Decode failures/slow fonts must not leave the notebook permanently hidden.
    await Promise.race([
      Promise.allSettled(pending),
      new Promise(resolve => { timeout = setTimeout(resolve, 2000); }),
    ]);
  } finally {
    clearTimeout(timeout);
  }
  // Commit saved sizes/positions before enabling the short opacity-only entrance.
  await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
  root.setAttribute('data-gm-diary-entry', 'ready');
  elements.post.setAttribute('aria-busy', 'false');
  diaryEntryStatus.remove();
  clearDiaryEntryPreview();
}
