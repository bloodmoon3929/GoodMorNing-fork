# 측정 기록 분석

앱의 **측정 시작 → 측정 종료**로 서버에 저장된 자유 사용 기록을 받아 페이지(화면)별로 분석합니다.

```powershell
pip install matplotlib                      # 위치 그림용 (없어도 표·CSV는 만듦)
python analysis/analyze.py                  # 공유 서버에서 받아 전체 분석
python analysis/analyze.py --page diary     # 다이어리 페이지만 상세 보고
python analysis/analyze.py --device mobile  # 휴대폰(폭 600px 미만) 세션만
python analysis/analyze.py --since 2026-12-05 --until 2026-12-06
python analysis/analyze.py --input 내보낸파일.jsonl
```

결과는 `analysis/results/<시각>/`에 생깁니다 (Git 제외). 먼저 `overview.md`를 열면 묶음별 페이지 표가 있고, 각 페이지 이름을 누르면 `pages/<화면>/report.md`로 갑니다.

| 파일 | 내용 |
|---|---|
| `overview.md` | 세션 수·사용 시간·기기, 묶음별 페이지 표, 많이 한 페이지 이동 |
| `pages.csv` | 페이지마다 도달률, 방문, 머문 시간(합계·중앙값), 3초 안에 나감, 기능·탭·드래그·스크롤, 측정을 끝낸 페이지 |
| `pages/<화면>/report.md` | 들어온 곳·나간 곳, 기능 사용, 스크롤, 탭·드래그 위치 그림 |
| `sessions.csv` | 세션마다 사용 시간, 기기, 본 페이지 수, 마지막 페이지, 탭·드래그 |
| `transitions.csv`, `actions.csv`, `pointers.csv` | 이동, 기능, 모든 탭·드래그 원자료 |
| `raw/sessions.jsonl` | 받은 그대로 |

## 페이지 관리 (`pages.json`)

- `pages`: 화면 코드 → 한글 이름과 묶음. 앱에 화면을 추가하면 한 줄 넣습니다.
- `actions`: 기능 코드 → 한글 이름.
- `groups`: 요약 표에 나오는 묶음 순서.

등록되지 않은 화면·기능은 보고서에 `(미등록)`으로 표시되고 `overview.md` 위쪽에 목록이 나옵니다.
