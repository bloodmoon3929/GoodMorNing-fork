"""Checked adaptations: sticker-only boards and account-owned cabinet settings."""
from pathlib import Path

def adapt_cabinet(html):
    def replace(old,new):
        nonlocal html
        if html.count(old)!=1: raise ValueError('Review pinned cabinet hook: '+old[:80])
        html=html.replace(old,new,1)
    reference=Path(__file__).resolve().parent.parent/'server/reference'
    helper=(reference/'cabinet.js').read_text(encoding='utf-8')
    css=(reference/'cabinet.css').read_text(encoding='utf-8')
    replace('const homeLayoutVersion = 3;',helper+'\nconst homeLayoutVersion = 3;')
    html=html.replace('</head>','<style>'+css+'</style><script>if(!["magnets","assets","browse","post"].some(key=>new URLSearchParams(location.search).has(key)))document.documentElement.setAttribute("data-gm-cabinet-entry","loading");</script></head>',1)
    replace('...asset, magnet: true, name: demoNames[index],', "...asset, magnet: true, finish: 'sticker', name: demoNames[index],")
    replace("const groups = mountedBoard ? [['볼록 스티커 추가', stickerAssets], ['3D 자석 추가', displayAssets]] : [['3D 모델 추가', assets]];", "const groups = [['스티커 추가', stickerAssets]];")
    replace("[['볼록 스티커', stickerAssets], ['3D 자석', displayAssets]]", "[['스티커', stickerAssets]]")
    replace("const homePreview = home ? readHomePreview() : null;", 'const homePreview = null; // Never restore another account from the old unscoped browser cache.')
    start=html.index('function migrateHomeStarter(items, version = 1) {')
    end=html.index('function readHomePreview()',start)
    html=html[:start]+'function migrateHomeStarter(items) { return items.map(asBoardSticker); }\n\n'+html[end:]
    start=html.index('function saveHomePreview(items) {')
    end=html.index('function openDatabase()',start)
    html=html[:start]+'function saveHomePreview() {} // Saved per account by the server.\n\n'+html[end:]
    replace("if (demo && !visitingDiary) return window.goodmorningBridge.readPost(postKey,", "if ((demo || home) && !visitingDiary) return window.goodmorningBridge.readPost(postKey,")
    replace('async function writePost(items, photo, diaryLayout) {', "async function writePost(items, photo, diaryLayout) {\n  if (home) return window.goodmorningBridge.writePost(postKey, {items:items.map(asBoardSticker), photo:null, diaryLayout:[], homeLayoutVersion, cabinetStyle:cabinetEditor.snapshot()});")
    replace("if (demo && !visitingDiary && mode === 'readonly')", "if ((demo || home) && !visitingDiary && mode === 'readonly')")
    replace("if (demo && !visitingDiary) {\n    window.goodmorningReadFailed", "if ((demo || home) && !visitingDiary) {\n    window.goodmorningReadFailed")
    replace("if (demo && !visitingDiary && !window.goodmorningReadFailed) window.goodmorningBridge.markReady();", "if ((demo || home) && !visitingDiary && !window.goodmorningReadFailed) window.goodmorningBridge.markReady();")
    replace('await revealDiaryEntry(Boolean(window.goodmorningReadFailed));', 'await revealDiaryEntry(Boolean(window.goodmorningReadFailed));\n  cabinetEditor?.ready(Boolean(window.goodmorningReadFailed));')
    replace('  pageExists = Boolean(post);', '  pageExists = Boolean(post);\n  cabinetEditor?.load(post?.cabinetStyle);')
    replace('const items = storedItems.filter(item => item && !item.sticker);', 'const items = storedItems.filter(item => item && !item.sticker).map(asBoardSticker);')
    replace("      applySafeColor(id);\n      try { localStorage.setItem(safeColorKey, id); } catch {}", "      cabinetEditor?.setColor(id);")
    replace('if (event.key === safeColorKey || event.key === null)', 'if (!home && (event.key === safeColorKey || event.key === null))')
    replace('if (event.persisted) applySafeColor(readSafeColor());','if (!home && event.persisted) applySafeColor(readSafeColor());')
    replace("  draft = published.map(item => ({ ...item }));", "  cabinetEditor?.start();\n  draft = published.map(item => ({ ...item }));")
    replace("  diaryPaperEditor?.cancel();", "  cabinetEditor?.cancel();\n  diaryPaperEditor?.cancel();")
    replace('    if (stored) {\n    published = items;', '    if (stored) {\n    cabinetEditor?.commit();\n    published = items;')
    # Generalize the existing selection tools to the cabinet's door plane.
    replace('const diaryObjectEditor = demo && !visitingDiary ? createDiaryObjectEditor() : null;', 'const diaryObjectEditor = (demo || home) && !visitingDiary ? createDiaryObjectEditor() : null;')
    replace("const plane = elements.post.querySelector('.diary-content-plane');", "const plane = elements.post.querySelector(home ? '.safe-placement-plane' : '.diary-content-plane');")
    replace('!saving && diaryOpen && selection', '!saving && (home || diaryOpen) && selection')
    replace("  if (!draft || saving) return;\n  if (asset.backendAssetId", "  if (!draft || saving) return;\n  asset = asBoardSticker(asset);\n  if (asset.backendAssetId")
    replace("selection.item.rotation = Math.round(((((value + 180) % 360) + 360) % 360 - 180) * 10) / 10;",
            "const rotation = Math.round(((((value + 180) % 360) + 360) % 360 - 180) * 10) / 10;\n    if(home) applyPlacement(selection.item,{rotation}); else selection.item.rotation=rotation;")
    replace("item.size = clamp(size, photo ? 20 : 12, photo ? 85 : 86);",
            "const nextSize=clamp(size, photo ? 20 : 12, photo ? 85 : 86);\n    if(home) applyPlacement(item,{size:nextSize}); else item.size=nextSize;")
    replace("Object.assign(selection.item, {size:Math.round(size*10)/10,",
            "(home ? applyPlacement : Object.assign)(selection.item, {size:Math.round(size*10)/10,")
    replace("const sticker = asset.finish === 'sticker';", "const sticker = true; // All board objects use the sticker renderer.")
    # Retain source sample files for compatibility, but no UI chooses the old magnet path.
    html=html.replace("'3D 자석'", "'스티커'")
    html=html.replace("'내 금고'", "'내 사물함'")
    return html
