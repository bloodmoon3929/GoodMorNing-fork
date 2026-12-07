"""Exercise the finalized Pages demo in Chrome with backend requests blocked."""
import functools
import json
import re
import sys
import tempfile
import threading
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

from playwright.sync_api import sync_playwright, expect

class Handler(SimpleHTTPRequestHandler):
    def log_message(self, *args):
        pass

artifact = Path(sys.argv[1]).resolve()
repository = sys.argv[2] if len(sys.argv) > 2 else 'GoodMorNing'

with tempfile.TemporaryDirectory() as temp:
    (Path(temp) / repository).symlink_to(artifact, target_is_directory=True)
    server = ThreadingHTTPServer(('127.0.0.1', 0), functools.partial(Handler, directory=temp))
    threading.Thread(target=server.serve_forever, daemon=True).start()
    origin = f'http://127.0.0.1:{server.server_port}'
    base = f'{origin}/{repository}/'
    with sync_playwright() as pw:
        browser = pw.chromium.launch(channel='chrome')
        context = browser.new_context(
            viewport={'width': 1280, 'height': 860}, reduced_motion='reduce',
        )
        def serve_static_only(route):
            url = route.request.url
            if not url.startswith(base) or any(name in url for name in (
                '/api/', '/auth/', 'runtime-config.json',
            )):
                route.abort()
            else:
                route.continue_()

        context.route('**/*', serve_static_only)
        page = context.new_page()
        page.set_default_timeout(7000)
        errors, requests = [], []
        page.on('pageerror', lambda e: errors.append(str(e)))
        page.on('request', lambda request: requests.append(request.url))
        page.on('response', lambda response: print('HTTP', response.status, response.url, flush=True) if response.status >= 400 else None)
        def accessible(p):
            p.wait_for_selector('flutter-view')
            p.evaluate("document.querySelector('flt-semantics-placeholder')?.click()")
            p.wait_for_selector('flt-semantics', state='attached')
        def open_url(path):
            page.goto(base + path)
            accessible(page)

        def enter_guestbook_note(note):
            entry = page.get_by_role('textbox', name='방문 인사')
            entry.click()
            expect(entry).to_be_focused()
            # Flutter may focus the browser field before its text input is ready.
            # Confirm the app received the text before clicking save.
            remaining = page.locator('flt-semantics').get_by_text(f'{300 - len(note)} characters remaining', exact=True).first
            for attempt in range(3):
                entry.press('Control+A')
                entry.press_sequentially(note, delay=35)
                try:
                    expect(remaining).to_be_visible(timeout=1800)
                    break
                except AssertionError:
                    if attempt == 2:
                        raise

        open_url('')
        expect(page.get_by_text('내 금고')).to_be_visible()
        page.get_by_role('button', name='시연 레이더', exact=True).click()
        expect(page.get_by_role('button', name='친구 대화')).to_have_count(0)
        page.get_by_role('button', name='시연 레이더 켜기').click()
        page.get_by_role('button', name='친구 추가', exact=True).first.click()
        expect(page.get_by_role('button', name='친구 추가됨', exact=True)).to_be_visible()
        expect(page.get_by_role('button', name='방명록', exact=True).first).to_be_visible()
        page.get_by_role('button', name=re.compile('구름 수집가')).click()
        expect(page.get_by_text('구름 수집가의 다이어리')).to_be_visible()
        # Wide screens show this diary's guestbook beside the diary.
        expect(page.get_by_text('이 다이어리의 방명록')).to_be_visible()
        enter_guestbook_note('시연 방명록 인사')
        page.get_by_role('button', name='인사 남기기').click()
        expect(page.get_by_role('button', name='인사 수정')).to_be_visible()
        expect(page.get_by_role('button', name='친구 요청', exact=True)).to_have_count(0)
        expect(page.get_by_role('button', name='대화', exact=True)).to_have_count(0)
        expect(page.get_by_role('button', name='굿즈 질문', exact=True)).to_have_count(0)
        expect(page.get_by_role('group', name='시연 방명록 인사', exact=True)).to_be_visible()
        page.get_by_role('button', name='시연 수집가 · 내 인사').click()
        expect(page.get_by_role('heading', name='수집가 소개')).to_be_visible()
        print('Radar, diary guestbook and friend request passed.', flush=True)
        open_url('')
        assert page.evaluate("Object.keys(localStorage).filter(k => k.startsWith('gm-study-v1:')).length") == 0
        page.get_by_role('button', name='측정 시작', exact=True).click()
        page.get_by_role('button', name='취소', exact=True).click()
        assert page.evaluate("Object.keys(localStorage).filter(k => k.startsWith('gm-study-v1:')).length") == 0
        page.get_by_role('button', name='측정 시작', exact=True).click()
        page.get_by_role('button', name='측정 시작', exact=True).last.click()
        expect(page.get_by_role('button', name='측정 종료')).to_be_visible()
        page.get_by_role('button', name='시연 레이더', exact=True).click()
        page.get_by_role('button', name='ETRI 더미 레이더 보기').click()
        expect(page.get_by_role('button', name=re.compile('ETRI 더미 수집가 ·'))).to_be_visible()
        page.get_by_role('button', name=re.compile('ETRI 더미 다이어리')).click()
        expect(page.get_by_text('ETRI 더미 다이어리', exact=True)).to_be_visible()
        page.get_by_role('button', name='방명록', exact=True).click()
        enter_guestbook_note('ETRI 방문 인사')
        expect(page.get_by_role('button', name='인사 남기기')).to_be_enabled()
        page.get_by_role('button', name='인사 남기기').click()
        expect(page.get_by_role('button', name='시연 수집가 · 내 인사')).to_be_visible()
        open_url('')
        page.get_by_role('button', name='시연 레이더', exact=True).click()
        page.get_by_role('button', name='ETRI 더미 레이더 보기').click()
        expect(page.get_by_role('button', name='친구 추가', exact=True)).to_be_visible()
        page.get_by_role('button', name='친구 추가', exact=True).click()
        page.get_by_role('button', name='방명록', exact=True).click()
        expect(page.get_by_role('group', name='ETRI 방문 인사', exact=True)).to_be_visible()
        open_url('')
        page.get_by_role('button', name='친구', exact=True).click()
        expect(page.get_by_role('group', name='ETRI 더미 수집가', exact=True)).to_be_visible()
        page.get_by_role('button', name='공개 다이어리', exact=True).first.click()
        expect(page.get_by_text('ETRI 더미 다이어리', exact=True)).to_be_visible()
        open_url('')
        page.get_by_role('button', name='시연 저장소', exact=True).click()
        page.get_by_role('button', name='방문한 다이어리', exact=True).click()
        page.get_by_role('button', name=re.compile('ETRI 더미 다이어리')).click()
        expect(page.get_by_text('ETRI 더미 다이어리', exact=True)).to_be_visible()
        open_url('')
        page.get_by_role('button', name='측정 종료').click()
        page.get_by_role('button', name='측정 기록', exact=True).click()
        with page.expect_download() as downloaded:
            page.get_by_role('button', name=re.compile(r'\d{4}-\d{2}-\d{2}')).click()
        document = json.loads(downloaded.value.path().read_text())
        events = document['events']
        assert document['ended_at'] and not document['storage_incomplete']
        assert events[0]['event'] == 'session_start' and events[-1]['event'] == 'session_end'
        assert [event['seq'] for event in events] == list(range(1, len(events) + 1))
        assert any(event['event'] == 'session_resumed' for event in events)
        assert {'safe', 'radar', 'sample_diary', 'guestbook', 'friends', 'diary_visits'} <= {
            event['screen'] for event in events if event['event'] == 'screen_view'
        }
        assert {'friend_request', 'guestbook_save'} <= {event.get('target') for event in events}
        assert any(event['event'] == 'pointer' and 0 <= event['data']['x_pct'] <= 100 for event in events)
        assert 'ETRI 방문 인사' not in json.dumps(document, ensure_ascii=False)
        assert '시연 수집가' not in json.dumps(document, ensure_ascii=False)
        print('ETRI visits, desktop friends and consented study export passed.', flush=True)
        open_url('admin/')
        expect(page.get_by_text('이 브라우저의 시연 저장소')).to_be_visible()
        expect(page.get_by_role('group', name=re.compile('방명록 인사 1개'))).to_be_visible()
        open_url('db/')
        catalog_input = page.get_by_role('textbox', name='상품명 또는 바코드')
        catalog_input.click()
        page.wait_for_timeout(160)
        catalog_input.press_sequentially('4521329188485', delay=20)
        expect(catalog_input).to_have_value('4521329188485')
        expect(page.get_by_role('group', name=re.compile('등신대 피카츄 인형 스마일'))).to_be_visible()
        expect(page.get_by_text('잠만보 봉제 인형', exact=False)).to_have_count(0)
        catalog_input.press('Control+A')
        catalog_input.press_sequentially('2000000000022', delay=20)
        expect(page.get_by_role('img', name=re.compile('김입덕의 친구 봉제인형.*더미 GS1'))).to_be_visible()
        open_url('')
        page.get_by_role('button', name='내 보물함', exact=True).first.click()
        page.get_by_role('button', name='스티커 만들기').click()
        with page.expect_file_chooser() as chooser:
            page.get_by_role('button', name='내 사진첩에서 선택', exact=True).click()
        chooser.value.set_files(artifact / 'assets/assets/samples/chiikawa-bear.jpg')
        page.get_by_role('button', name='미리보기', exact=True).click()
        expect(page.get_by_role('img', name='굿즈 미리보기')).to_be_visible()
        page.get_by_role('button', name='영역 다시 선택').click()
        page.get_by_role('checkbox', name='사진 전체 사용').click()
        page.get_by_role('button', name='미리보기', exact=True).click()
        sticker_name = page.get_by_role('textbox', name='스티커 이름')
        sticker_name.click()
        expect(sticker_name).to_be_focused()
        page.wait_for_timeout(160)
        sticker_name.press('Control+A')
        page.keyboard.insert_text('브라우저 곰인형 스티커')
        expect(sticker_name).to_have_value('브라우저 곰인형 스티커')
        expect(page.get_by_text(f"{60 - len('브라우저 곰인형 스티커')} characters remaining").first).to_be_visible()
        page.get_by_role('button', name='다음 · 굿즈 연결').click()
        barcode = page.get_by_role('textbox', name='바코드 번호')
        barcode.click()
        page.wait_for_timeout(160)
        barcode.press_sequentially('4582662905672', delay=20)
        expect(barcode).to_have_value('4582662905672')
        page.get_by_role('button', name='번호로 찾기').click()
        expect(page.get_by_role('img', name=re.compile('치이카와의 곰 인형 시연용 기본 상품 목록'))).to_be_visible()
        page.get_by_role('button', name='이 상품 확인하기').click()
        expect(page.get_by_text('이 상품이 맞나요?')).to_be_visible()
        page.get_by_role('button', name='맞아요 · 이 상품으로 만들기').click()
        expect(page.get_by_role('button', name=re.compile('브라우저 곰인형 스티커'))).to_be_visible()
        open_url('admin/')
        expect(page.get_by_text('브라우저 곰인형 스티커', exact=False)).to_be_visible()
        expect(page.get_by_text('치이카와의 곰 인형 · 4582662905672', exact=False)).to_be_visible()
        open_url('')
        page.get_by_role('button', name='내 보물함', exact=True).first.click()
        page.get_by_role('button', name='스티커 만들기').click()
        page.get_by_role('button', name='더미 사진첩 열기', exact=True).click()
        expect(page.get_by_text('최근 항목', exact=True)).to_be_visible()
        expect(page.get_by_role('button', name='내 사진첩 사용')).to_be_visible()
        page.get_by_role('button', name=re.compile('루캅 미니어처 컬렉션 은혼')).click()
        page.get_by_role('button', name='미리보기', exact=True).click()
        page.get_by_role('button', name='다음 · 굿즈 연결').click()
        expect(page.get_by_role('group', name=re.compile('루캅.*가샤폰 공식 링크'))).to_be_visible()
        demo_code = page.get_by_role('textbox', name='바코드 번호')
        demo_code.click()
        expect(demo_code).to_have_value('4535123852138')
        expect(page.get_by_role('button', name='상품 출처 보기')).to_be_visible()
        page.get_by_role('button', name='이 바코드 상품으로 만들기').click()
        expect(page.get_by_role('button', name=re.compile('루캅 미니어처 컬렉션 은혼'))).to_be_visible()
        open_url('admin/')
        expect(page.get_by_text('루캅 미니어처 컬렉션 은혼 · 4535123852138', exact=False)).to_be_visible()
        print('JPEG sticker, sample barcode and catalog save passed.', flush=True)
        open_url('')
        page.get_by_role('button', name='내 보물함', exact=True).first.click()
        page.get_by_role('button', name=re.compile('브라우저 곰인형 스티커')).click()
        page.get_by_role('button', name='금고에 붙이기').click()
        page.get_by_role('button', name='저장', exact=True).click()
        expect(page.get_by_role('button', name='금고 꾸미기')).to_be_visible()
        page.get_by_role('button', name='금고 꾸미기').click()
        page.get_by_role('button', name=re.compile(r'폴라로이드 \d+')).click()
        with page.expect_file_chooser() as photo:
            page.get_by_role('button', name='사진을 폴라로이드로 올리기').click()
        photo.value.set_files(artifact / 'assets/assets/samples/photozone.jpg')
        expect(page.get_by_role('button', name=re.compile('폴라로이드 붙이기'))).to_be_visible()
        page.get_by_role('button', name='저장', exact=True).click()
        expect(page.get_by_role('button', name='금고 꾸미기')).to_be_visible()
        open_url('')
        def saved_page(key):
            return page.evaluate("""async (key) => {
            const database = await new Promise((resolve, reject) => {
              const request = indexedDB.open('goodmorning-pages-demo');
              request.onsuccess = () => resolve(request.result);
              request.onerror = reject;
            });
            const request = database.transaction('collection', 'readonly').objectStore('collection').get('state');
            return new Promise((resolve, reject) => {
              request.onsuccess = () => resolve(JSON.parse(request.result).pages[key]);
              request.onerror = reject;
            });
        }""", key)

        safe = saved_page('home-note')
        assert any(item['name'] == '브라우저 곰인형 스티커' for item in safe['items'])
        assert len(safe['diaryLayout']) == 1 and safe['diaryLayout'][0]['file']['__gmAsset'], safe['diaryLayout']
        print('Sticker and polaroid placement survived a reload in the safe.', flush=True)
        page.get_by_role('button', name='내 보물함', exact=True).first.click()
        page.get_by_role('button', name=re.compile('브라우저 곰인형 스티커')).click()
        page.get_by_role('button', name='삭제', exact=True).click()

        def confirm_trash(button):
            name = page.get_by_role('textbox', name='삭제할 에셋 이름')
            name.click()
            expect(name).to_be_focused()
            page.wait_for_timeout(160)
            page.keyboard.insert_text('브라우저 곰인형 스티커')
            expect(name).to_have_value('브라우저 곰인형 스티커')
            page.get_by_role('button', name=button, exact=True).last.click()

        confirm_trash('휴지통으로 이동')
        page.get_by_role('button', name='휴지통', exact=True).click()
        page.get_by_role('button', name='영구 삭제', exact=True).click()
        confirm_trash('영구 삭제')
        expect(page.get_by_text('휴지통이 비어 있어요.')).to_be_visible()
        open_url('admin/')
        expect(page.get_by_text('브라우저 곰인형 스티커', exact=False)).to_have_count(0)
        print('Permanent deletion also removed the sticker from the demo admin view.', flush=True)
        open_url('')
        page.get_by_role('button', name='다이어리', exact=True).click()
        def drag_from(target, distance, *, inset=.5):
            expect(target).to_be_visible()
            box = target.bounding_box()
            x = box['x'] + box['width'] * inset
            y = box['y'] + box['height'] * .55
            page.mouse.move(x, y)
            page.mouse.down()
            page.mouse.move(x + distance, y, steps=18)
            page.mouse.up()

        first_cover = page.get_by_role('button', name=re.compile('나의 수집 다이어리 이름 바꾸기'))
        drag_from(first_cover, -390)
        page.get_by_role('button', name='새 다이어리', exact=True).click()
        book = page.get_by_role('textbox', name='다이어리 이름')
        book.click()
        expect(book).to_be_focused()
        page.keyboard.insert_text('별도의 수집 다이어리')
        page.get_by_role('button', name='만들기', exact=True).click()
        page.get_by_role('button', name='별도의 수집 다이어리 이름 바꾸기').click()
        title_input = page.get_by_role('textbox', name='표지 이름')
        title_input.click()
        expect(title_input).to_be_focused()
        page.wait_for_timeout(160)
        expect(title_input).to_have_value('별도의 수집 다이어리')
        title_input.press('Control+A')
        page.keyboard.insert_text('새로운 수집 기록')
        expect(title_input).to_have_value('새로운 수집 기록')
        expect(page.get_by_text(f"{24 - len('새로운 수집 기록')} characters remaining").first).to_be_visible()
        page.get_by_role('button', name='저장', exact=True).click()
        renamed = page.get_by_role('button', name='새로운 수집 기록 이름 바꾸기')
        expect(renamed).to_be_visible()
        cover = page.get_by_role('button', name='새로운 수집 기록 펼치기', exact=True)
        cover.click()
        first_edge = page.get_by_role('button', name='왼쪽 모서리, 표지 닫기')
        drag_from(first_edge, 185)
        expect(renamed).to_be_visible()
        cover.click()
        page.get_by_role('button', name='새 장', exact=True).click()
        expect(page.get_by_text('2번째 장', exact=True).last).to_be_visible()
        expect(page.get_by_role('button', name='이 장 편집', exact=True)).to_be_visible()
        expect(page.get_by_role('button', name='게시', exact=True)).to_have_count(0)
        page.get_by_role('button', name='다이어리 목록', exact=True).click()
        expect(cover).to_be_visible()
        cover.click()
        expect(page.get_by_text('2번째 장', exact=True).last).to_be_visible()
        page.get_by_role('button', name='홈', exact=True).click()
        page.get_by_role('button', name='금고 열기', exact=True).first.click()
        page.get_by_role('button', name='새로운 수집 기록 꺼내기', exact=True).click()
        expect(renamed).to_be_visible()
        cover.click()
        expect(page.get_by_text('2번째 장', exact=True).last).to_be_visible()
        drag_from(page.get_by_role('button', name='왼쪽 모서리, 이전 장', exact=True), 185)
        expect(page.get_by_text('1번째 장', exact=True).last).to_be_visible()
        # A desktop drag still works immediately from the sidebar onto the right page.
        desktop_tile = page.get_by_role('button', name=re.compile('김입덕 붙이기')).first
        expect(desktop_tile).to_be_in_viewport()
        tile_box = desktop_tile.bounding_box()
        desktop_book = page.get_by_role('group', name='다이어리 본문', exact=True)
        book_box = desktop_book.bounding_box()
        page.mouse.move(tile_box['x'] + tile_box['width'] / 2, tile_box['y'] + tile_box['height'] / 2)
        page.mouse.down()
        page.mouse.move(book_box['x'] + book_box['width'] * .78, book_box['y'] + book_box['height'] * .65, steps=20)
        page.mouse.up()
        expect(desktop_book.get_by_role('button', name='김입덕', exact=True)).to_be_visible()
        page.get_by_role('button', name='게시', exact=True).click()
        expect(page.get_by_role('button', name='이 장 편집', exact=True)).to_be_visible()
        page.get_by_role('button', name='훔쳐보기', exact=True).click()
        page.get_by_role('button', name='내 다이어리 공개하기', exact=True).click()
        page.get_by_text('새로운 수집 기록', exact=True).click()
        page.get_by_role('button', name='다이어리 전체 공개', exact=True).click()
        page.get_by_role('button', name=re.compile('새로운 수집 기록.*시연 수집가')).click()
        drag_from(page.get_by_role('button', name='오른쪽 모서리, 다이어리 펼치기', exact=True), -175)
        expect(page.get_by_text('1번째 장', exact=True)).to_be_visible()
        drag_from(page.get_by_role('button', name='오른쪽 모서리, 다음 장', exact=True), -175)
        expect(page.get_by_text('2번째 장', exact=True)).to_be_visible()
        print('A separate diary and a new page in reading mode passed.', flush=True)
        print('Catalog and admin persistence passed.', flush=True)
        assert not errors, errors
        assert not [url for url in requests if '/api/' in url or '/auth/' in url or 'runtime-config' in url or not url.startswith(origin)], requests
        context.close()
        fresh = browser.new_context(
            viewport={'width': 390, 'height': 844}, is_mobile=True,
            has_touch=True, device_scale_factor=2,
        )
        fresh.route('**/*', serve_static_only)
        page = fresh.new_page()
        page.set_default_timeout(7000)
        open_url('admin/')
        expect(page.get_by_role('group', name=re.compile('방명록 인사 0개'))).to_be_visible()
        open_url('')
        expect(page.get_by_text('내 금고')).to_be_visible()
        page.get_by_role('button', name='시연 레이더', exact=True).click()
        page.get_by_role('button', name='시연 레이더 켜기').click()
        page.get_by_role('button', name='방명록', exact=True).first.click()
        expect(page.get_by_role('textbox', name='방문 인사')).to_be_visible()
        open_url('')
        page.get_by_role('tab', name='친구', exact=True).click()
        expect(page.get_by_role('heading', name='친구 목록')).to_be_visible()
        open_url('')
        page.get_by_role('tab', name='다이어리', exact=True).click()
        page.get_by_role('button', name='나의 수집 다이어리 펼치기', exact=True).tap()
        expect(page.get_by_role('button', name='보물함', exact=True)).to_be_visible()
        expect(page.get_by_role('button', name='이 장 편집', exact=True)).to_be_visible()
        reading_area = page.get_by_role('group', name='다이어리 본문', exact=True)
        # Use real touch for a short swipe starting inside the page.
        box = reading_area.bounding_box()
        cdp = fresh.new_cdp_session(page)
        x = round(box['x'] + box['width'] * .56)
        y = round(box['y'] + box['height'] * .52)
        cdp.send('Input.dispatchTouchEvent', {'type': 'touchStart', 'touchPoints': [{'x': x, 'y': y}]})
        for delta in range(10, 61, 10):
            cdp.send('Input.dispatchTouchEvent', {'type': 'touchMove', 'touchPoints': [{'x': x - delta, 'y': y}]})
        cdp.send('Input.dispatchTouchEvent', {'type': 'touchEnd', 'touchPoints': []})
        expect(page.get_by_role('button', name='왼쪽 모서리, 이전 장')).to_be_visible()
        page.get_by_role('button', name='다이어리 목록', exact=True).tap()
        page.get_by_role('button', name='나의 수집 다이어리 펼치기', exact=True).tap()
        expect(page.get_by_role('button', name='왼쪽 모서리, 이전 장')).to_be_visible()
        # A slightly diagonal swipe should scroll across the book without turning.
        def touch_drag(x, y, dx, dy, *, hold=False):
            cdp.send('Input.dispatchTouchEvent', {'type': 'touchStart', 'touchPoints': [{'x': x, 'y': y}]})
            if hold:
                expect(page.get_by_role('button', name='보물함 닫기', exact=True)).to_have_count(0)
            for step in range(1, 9):
                point = {'x': round(x + dx * step / 8), 'y': round(y + dy * step / 8)}
                cdp.send('Input.dispatchTouchEvent', {'type': 'touchMove', 'touchPoints': [point]})
                if hold:
                    page.wait_for_timeout(22)
            cdp.send('Input.dispatchTouchEvent', {'type': 'touchEnd', 'touchPoints': []})

        before = reading_area.bounding_box()
        x = round(before['x'] + before['width'] * .52)
        y = round(before['y'] + before['height'] * .46)
        touch_drag(x, y, -62, -55)
        page.wait_for_timeout(380)
        scrolled = reading_area.bounding_box()
        assert scrolled['y'] < before['y'] - 12, (before, scrolled)
        expect(page.get_by_text('2번째 장', exact=True)).to_be_visible()
        touch_drag(x, y - 48, 0, 150)
        page.wait_for_timeout(420)

        drawer = page.get_by_role('button', name='보물함', exact=True)
        before = reading_area.bounding_box()
        drawer.tap()
        expect(page.get_by_role('button', name=re.compile(r'폴라로이드 \d+'))).to_be_in_viewport()
        after = reading_area.bounding_box()
        assert all(abs(before[k] - after[k]) <= 2 for k in ('x', 'y', 'width', 'height')), (before, after)
        sticker = page.get_by_role('button', name=re.compile('김입덕의 친구 붙이기')).first
        expect(sticker).to_be_in_viewport()
        tile = sticker.bounding_box()
        x = round(tile['x'] + tile['width'] / 2)
        y = round(tile['y'] + tile['height'] / 2)
        touch_drag(x, y, -54, 0)
        expect(page.get_by_role('button', name='이 장 편집', exact=True)).to_be_visible()
        expect(sticker).to_be_in_viewport()

        target_x = round(after['x'] + after['width'] * .73)
        target_y = round(after['y'] + after['height'] * .90)
        assert target_y > tile['y'] - 115, (tile, target_y)
        touch_drag(x, y, target_x - x, target_y - y, hold=True)
        expect(page.get_by_role('button', name='보물함 닫기', exact=True)).to_have_count(0)
        expect(reading_area.get_by_role('button', name='김입덕의 친구', exact=True)).to_be_visible()
        page.get_by_role('button', name='게시', exact=True).tap()
        expect(page.get_by_role('button', name='이 장 편집', exact=True)).to_be_visible()
        placed = [item for item in saved_page('page:2')['items'] if item['name'] == '김입덕의 친구']
        assert len(placed) == 1 and 59 <= placed[0]['x'] <= 64 and 80 <= placed[0]['y'] <= 86, placed

        drawer.tap()
        page.get_by_role('button', name=re.compile('김입덕 붙이기')).first.tap()
        expect(reading_area.get_by_role('button', name='김입덕', exact=True)).to_be_visible()
        expect(page.get_by_role('button', name='보물함 닫기', exact=True)).to_have_count(0)
        print('Mobile diagonal scroll, tap-to-place and long-press drag at a specific point passed.', flush=True)
        assert page.evaluate('document.documentElement.scrollWidth === innerWidth')
        open_url('')

        def mobile_header_anchors(study_label):
            radar = page.get_by_role('button', name='시연 레이더', exact=True)
            account = page.get_by_role('button', name='시연 저장소', exact=True)
            study = page.get_by_role('button', name=study_label, exact=True)
            for control in (radar, account, study):
                expect(control).to_be_in_viewport()
            radar_box = radar.bounding_box()
            account_box = account.bounding_box()
            study_box = study.bounding_box()
            width = page.evaluate('innerWidth')
            assert 0 <= width - (account_box['x'] + account_box['width']) <= 12, account_box
            assert abs(account_box['x'] - (radar_box['x'] + radar_box['width'])) <= 4, (radar_box, account_box)
            assert study_box['x'] + study_box['width'] <= radar_box['x'] + 1, (study_box, radar_box)
            assert page.evaluate('document.documentElement.scrollWidth === innerWidth')
            return radar_box['x'], account_box['x']

        for mobile_width in (280, 320, 360, 390):
            page.set_viewport_size({'width': mobile_width, 'height': 844})
            idle = mobile_header_anchors('측정 시작')
            page.get_by_role('button', name='측정 시작', exact=True).tap()
            page.get_by_role('button', name='측정 시작', exact=True).last.tap()
            active = mobile_header_anchors('측정 종료')
            assert all(abs(a - b) <= 1 for a, b in zip(idle, active)), (idle, active)
            page.get_by_role('button', name='측정 종료', exact=True).tap()
            stopped = mobile_header_anchors('측정 시작')
            assert all(abs(a - b) <= 1 for a, b in zip(idle, stopped)), (idle, stopped)
        print('Mobile radar and account stayed adjacent at the right edge in every study state.', flush=True)

        page.get_by_role('button', name='측정 시작', exact=True).tap()
        page.get_by_role('button', name='측정 시작', exact=True).last.tap()
        expect(page.get_by_role('button', name='측정 종료')).to_be_visible()
        page.get_by_role('button', name='시연 레이더', exact=True).tap()
        expect(page.get_by_role('button', name='시연 레이더 켜기')).to_be_visible()
        mobile_events = page.evaluate("""() => Object.entries(localStorage)
          .filter(([key]) => /^gm-study-v1:[^:]+:[0-9]+$/.test(key))
          .map(([, value]) => JSON.parse(value))""")
        assert any(row['event'] == 'pointer' and row['data']['kind'] == 'touch' for row in mobile_events)
        print('Mobile book dimensions, touch measurement and browser isolation passed.', flush=True)
        browser.close()
