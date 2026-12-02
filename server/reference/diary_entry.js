// Hide the prototype placeholders before hydration; reveal saved positions once.
let diaryEntryFinished = false;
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
}
