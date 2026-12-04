# 측정 기록 분석

앱의 **측정 시작 → 측정 종료**로 서버에 저장된 자유 사용 기록을 받아 페이지(화면)별로 분석합니다.

```powershell
pip install matplotlib                      # 위치 그림용 (없어도 표·CSV는 만듦)
python analysis/analyze.py                  # 공유 서버에서 받아 전체 분석
python analysis/analyze.py --page diary     # 다이어리 페이지만 상세 보고
python analysis/analyze.py --device mobile  # 휴대폰(폭 600px 미만) 세션만
python analysis/analyze.py --since 2026-12-05 --until 2026-12-06
python analysis/analyze.py --input 내보낸파일.jsonl
python analysis/analyze.py --api http://127.0.0.1:8790 --out analysis/results/local
```

결과는 `analysis/results/<시각>/`에 생깁니다 (Git 제외). **`report.html`** 하나를 브라우저로 열면 표와 그림을 모두 볼 수 있고, 같은 내용이 `overview.md`와 `pages/<화면>/report.md`에도 있습니다.

## 예시 결과 (`example/`)

`example/`은 로컬 서버에 새로 빌드한 앱을 띄우고 브라우저 자동 조작으로 만든 세션 4개(PC 1, 휴대폰 3)의 분석 결과입니다. 실제 참가자 기록이 아닙니다. 스크립트가 일부러 빈 곳을 누르고 연타해서 "반응 없는 탭" 비율이 높고, 같은 좌표를 반복해 눌러 그림의 점이 겹쳐 있습니다. `POST /api/stickers/preview` 503은 로컬에 AI 작업기를 켜지 않아 생긴 실패입니다. `example/raw/sessions.jsonl`로 다시 돌려 볼 수 있습니다.

```powershell
python analysis/analyze.py --input analysis/example/raw/sessions.jsonl --out analysis/results/example
```

## 결과 파일

| 파일 | 내용 |
|---|---|
| `report.html` | 아래 모든 표와 그림을 한 파일로 |
| `overview.md` | 세션 수·사용 시간·기기, 묶음별 페이지 표, 다이어리 장별 표, 작업 성공·실패, 요청 실패, 앱 오류, 단계별 이탈, 기능 발견, 휴대폰·PC 비교, 많이 한 이동, 왔다 갔다 |
| `pages/<화면>/report.md` | 들어온 곳·나간 곳, 누른 컨트롤, 반응 없는 탭이 많은 컨트롤, 기능 사용, 요청·오류, (다이어리) 장별 표, 탭·드래그 위치 그림 |
| `pages.csv` | 페이지마다 도달률, 방문, 머문 시간, 3초 안에 나감, 기능·탭·반응 없는 탭·연타·요청 실패 |
| `diary.csv` | 다이어리 장마다 본 세션, 보기 횟수, 편집 중 보기, 머문 시간, 탭, 많이 쓴 기능 |
| `elements.csv` | 페이지·컨트롤(종류와 이름)마다 탭 수와 반응 없는 탭 |
| `requests.csv`, `results.csv`, `errors.csv` | 요청 경로별 횟수·실패율·응답 시간, 작업 성공·실패와 이유, 오류 종류 |
| `funnels.csv`, `milestones.csv`, `features.csv` | 흐름 단계별 남은 세션, 기능을 처음 쓰기까지 걸린 시간, 기능별 사용 세션 |
| `devices.csv` | 휴대폰·PC별 세션, 사용 시간, 반응 없는 탭 비율, 요청 실패 |
| `sessions.csv`, `transitions.csv`, `back_and_forth.csv` | 세션 요약, 페이지 이동, A→B→A 이동 |
| `actions.csv`, `pointers.csv` | 기능, 모든 탭·드래그 원자료 |
| `raw/sessions.jsonl` | 받은 그대로 |

## 판단 기준 (`analyze.py` 위쪽 상수)

- 반응 없는 탭: 탭 뒤 1초 안에 화면 이동·기능·장 넘김·요청·작업 결과가 없음 (입력칸 탭 제외)
- 연타: 1초 안에 화면 6% 반경에서 3번 이상
- 왔다 갔다: A→B→A에서 B에 5초 미만
- 휴대폰: 화면 폭 600px 미만

## 페이지 관리 (`pages.json`)

- `pages`: 화면 코드 → 한글 이름과 묶음. 앱에 화면을 추가하면 한 줄 넣습니다.
- `actions`: 기능 코드 → 한글 이름.
- `groups`: 요약 표에 나오는 묶음 순서.
- `tasks`: 성공·실패를 기록하는 작업 코드 → 한글 이름.
- `funnels`: 흐름 이름 → 단계 목록. 단계는 `screen:<화면>`, `action:<기능>`, `result:<작업>:success`, `page:<장 번호>`.
- `milestones`: 이름 → 단계 하나. 세션 시작부터 처음 도달하기까지 걸린 시간을 봅니다.

등록되지 않은 화면·기능은 보고서에 `(미등록)`으로 표시되고 `overview.md` 위쪽에 목록이 나옵니다.

## 기록되는 것

화면·기능 이름, 시각, 탭·드래그의 화면 대비 % 위치와 누른 조작의 종류·이름(앱 고정 문구만), 다이어리 장 번호, 서버 요청 경로(식별자는 `:id`)·응답 코드·시간, 작업 성공·실패, 오류 종류. 입력한 글, 계정, 사진, GPS는 기록하지 않습니다 (`docs/PRIVACY.md`).
