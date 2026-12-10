<p align="center">
  <img src="assets/brand/logo.png" width="96" alt="SkillsCEO logo">
</p>

<h1 align="center">SkillsCEO</h1>

<p align="center">AI 스킬, 프롬프트, 프로젝트 지침을 로컬에서 관리하는 데스크톱 도구</p>

<p align="center">
  <a href="README.md">简体中文</a> ·
  <a href="README.en.md">English</a> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.ru.md">Русский</a> ·
  한국어
</p>

<p align="center">
  <a href="#주요-기능">주요 기능</a> ·
  <a href="#시작하기">시작하기</a> ·
  <a href="#사용-방법">사용 방법</a> ·
  <a href="docs/README.md">상세 문서(중국어)</a>
</p>

---

SkillsCEO는 Rust와 eframe / egui로 만들었습니다. 각 에이전트의 `SKILL.md`를 한곳에서 보고, 즐겨찾기·태그·스킬 그룹으로 정리하며, 스킬을 에이전트나 프로젝트에 추가할 수 있습니다. 프롬프트는 로컬 TXT 파일로 저장되며 편집, 검색, 템플릿 재사용을 지원합니다.

## 주요 기능

| 기능 | 설명 |
| --- | --- |
| 스킬 라이브러리 | 로컬 스킬 디렉터리를 검사하고 이름·설명·경로로 검색하며, 소스·그룹·태그·즐겨찾기 필터를 조합 |
| 정리 | 즐겨찾기, 태그, 스킬 그룹, 모두 선택·선택 반전, 여러 스킬 일괄 작업 |
| 에이전트 관리 | 대상 디렉터리를 설정하고 스킬을 복사 또는 링크로 추가·제거 |
| 스킬 센터 | 선택한 소스의 스킬 디렉터리 전체를 SkillsCenter로 옮겨 스크립트와 리소스를 한곳에서 관리 |
| 중복 정리 | 문서 내용 해시로 중복 위치를 찾고, 사본과 링크를 확인한 뒤 삭제 |
| 스킬 가져오기 | 스킬 폴더나 ZIP을 끌어 놓고 미리 본 뒤 스킬 센터로 가져오며, 소스별로 자동 그룹화 |
| 수동 인식 | 형식이 잘못된 스킬 문서에 이름과 설명을 등록하고 원문 표시 |
| 프로젝트 | 프로젝트 폴더를 등록하거나 만들고, 스킬을 추가하며, 프로젝트 `AGENTS.md`를 읽고 만들고 편집 |
| 프롬프트와 템플릿 | TXT 보기와 편집, 검색, 정렬, 본문 복사, 자주 쓰는 프롬프트를 템플릿으로 저장 |
| 테마와 언어 | 라이트, 다크, 시스템 설정 테마. 화면은 简体中文과 English를 지원하며 즉시 전환 |

상단 내비게이션은 전용 아이콘을 사용하며 좁은 창에서는 간결한 배치로 바뀝니다. 사용자 지정 제목 표시줄은 끌기, 두 번 클릭으로 최대화, 최소화·최대화/이전 크기로·닫기를 지원합니다.

## 시작하기

### 소스에서 실행

Windows에서는 Rust stable, MSVC C++ 도구 체인, Windows SDK가 필요합니다.

```powershell
git clone https://github.com/vhoom/skillsCEO.git
cd skillsCEO
cargo run --locked
```

### Debug 빌드

```powershell
cargo build --locked
```

Windows 실행 파일은 `target/debug/skillsceo.exe`에 생성됩니다.

| Windows 아키텍처 | Rust 대상 | 명령 |
| --- | --- | --- |
| x64 | `x86_64-pc-windows-msvc` | `cargo win64` |
| x86 | `i686-pc-windows-msvc` | `cargo win32` |
| ARM64 | `aarch64-pc-windows-msvc` | `cargo winarm64` |

아키텍처별로 해당 Rust 대상과 MSVC 빌드 구성 요소가 필요합니다. 다른 플랫폼에서는 해당 시스템에 네이티브 빌드 환경을 갖춰야 합니다. [빌드와 플랫폼](docs/10-packaging-platforms.md)

### Windows 포터블 패키지 만들기

```powershell
./scripts/package-windows.ps1
```

`dist/`에 저장됩니다. 압축을 풀고 `skillsceo.exe`를 실행하세요. GitHub Actions의 수동 빌드로 x64, x86, ARM64 산출물을 만들 수 있습니다. [Windows 빌드 워크플로](.github/workflows/windows-build.yml)

## 사용 방법

### 1. 디렉터리 설정

"설정"을 열고 "스킬 디렉터리"에 스킬 소스를, "관리하는 에이전트"에 대상 디렉터리를 추가합니다. 처음 실행하면 일반적인 앱의 기본 디렉터리를 불러오며, `~/`는 현재 사용자의 홈 디렉터리로 바뀝니다.

일반적인 스킬 디렉터리 구조입니다.

```text
<에이전트 앱 디렉터리>/
└── skills/
    └── example-skill/
        ├── SKILL.md
        ├── scripts/
        └── assets/
```

스킬 문서는 YAML 프런트매터로 이름과 설명을 지정합니다.

```markdown
---
name: example-skill
description: 스킬의 용도
---

# Example Skill

스킬 지침 본문.
```

### 2. 스킬 보기와 정리

스킬 라이브러리에서 검색하고 소스, 그룹, 태그, 즐겨찾기 필터를 조합합니다. 상태 표시줄에 "모두 선택"과 "선택 반전"이 있으며, 여러 스킬을 선택하면 태그 설정이나 그룹·프로젝트·에이전트 추가를 한 번에 할 수 있습니다.

스킬 이름을 클릭하면 원문과 경로를 볼 수 있습니다. 그룹 제목 줄에서 그룹 편집, 에이전트에 적용하거나 적용 해제, 폴더로 복사, 그룹 제거를 할 수 있습니다. [라이브러리와 정리](docs/02-library-collections.md)

### 3. 에이전트나 프로젝트에 추가

에이전트 작업의 기본값은 "디렉터리 링크 만들기"입니다. 스킬 센터의 스킬은 링크되고, 일반 소스 디렉터리의 스킬은 디렉터리째 복사됩니다. Windows에서는 디렉터리 정션을, macOS / Linux에서는 디렉터리 심볼릭 링크를 사용합니다.

"프로젝트에 추가"는 스크립트와 리소스를 포함한 스킬 디렉터리 전체를 `<프로젝트>/skills/`에 복사합니다. 프로젝트 상세 영역에서 프로젝트 스킬과 루트의 `AGENTS.md`를 관리할 수 있습니다. [에이전트와 프로젝트](docs/03-installation-projects.md)

### 4. 가져오기와 통합 관리

스킬 폴더나 ZIP을 창에 끌어 놓거나 "스킬 가져오기" 페이지에서 ZIP을 선택하고, 미리보기를 확인한 뒤 스킬 센터로 가져옵니다.

설정에서 소스 디렉터리를 "자동 관리에 추가"하거나 "저장소로 한 번 수납"을 클릭하면, 스킬 디렉터리를 먼저 저장소에 복사한 뒤 원래 디렉터리를 삭제하거나 정션으로 바꿉니다. 자동 관리는 기본적으로 정션을 만들고, 수동 수납은 먼저 묻습니다. 스킬 센터는 앱 데이터 디렉터리의 `skills-center/skills/`입니다. [가져오기](docs/07-skill-import.md) · [자동 관리](docs/04-managed-directories.md)

### 5. 프롬프트 관리

프롬프트 페이지에서 TXT를 만들거나 편집하고, 파일 이름·설명·본문으로 검색하며, 이름·수정한 날짜·크기로 정렬합니다. 자주 쓰는 내용은 템플릿으로 만들 수 있고, 템플릿을 불러오면 독립된 초안이 생성됩니다.

프롬프트는 데이터 디렉터리의 `prompts/`에, 템플릿은 `prompt-templates/`에 저장됩니다. [프롬프트와 템플릿](docs/06-prompts-templates.md)

## 단축키

| 단축키 | 작업 |
| --- | --- |
| `Ctrl+F` | 스킬 라이브러리나 프롬프트 목록에서 검색 상자로 이동 |
| `Esc` | 검색 상자에 포커스가 있으면 검색어 지우기, 아니면 열린 대화 상자 닫기 |
| `Ctrl+S` | 편집기에서 파일 이름, 설명, 본문 저장 |
| `Enter` | 기본 작업이 있는 대화 상자 확인 또는 태그 추가 |

macOS에서는 해당하는 `Command` 단축키를 사용합니다.

## 로컬 데이터

| 빌드 모드 | 데이터 디렉터리 |
| --- | --- |
| Debug | 컴파일 시점 프로젝트 루트의 `.skillceo/` |
| Release | 현재 사용자 홈 디렉터리의 `.skillceo/` |

디렉터리는 빌드 모드로 결정됩니다. "정보" 페이지에 실제 설정 파일 경로가 표시됩니다.

```text
.skillceo/
├── preferences.json       설정, 즐겨찾기, 태그, 그룹, 프로젝트
├── skill-index.json       스킬 이름과 위치 색인
├── skills-center/skills/  통합 관리하는 스킬
├── prompts/               프롬프트 TXT
└── prompt-templates/      프롬프트 템플릿
```

즐겨찾기, 태그, 그룹은 원본 `SKILL.md`의 SHA-256으로 스킬과 연결되므로 같은 문서의 사본은 정리 정보를 공유합니다. [데이터와 설정](docs/01-startup-settings-data.md)

## 개발

```powershell
cargo fmt --all -- --check
cargo check --locked
cargo clippy --locked -- -D warnings
```

개발용 미리보기 내보내기:

```powershell
cargo run --locked --features ui-preview -- --capture-ui
```

미리보기는 중국어와 영어, 라이트와 다크 테마, 좁은 창, 주요 페이지를 포함합니다. 스크린샷과 창 속성 보고서는 데이터 디렉터리의 `previews/`에 저장되며 완료되면 자동으로 종료됩니다.

```text
assets/
├── brand/                 브랜드 로고
└── icons/                 내비게이션과 작업 PNG 아이콘
src/
├── main.rs                창 진입점
├── app.rs / app/          페이지 상태, 백그라운드 작업, 작업 조정
├── domain/                스킬·컬렉션·설정 모델과 지역별 문구
├── defaults/              스킬 소스와 에이전트 기본 디렉터리
├── infrastructure/        파일 작업, 링크, 가져오기, 저장
└── ui/                    페이지, 위젯, 테마, 사용자 지정 제목 표시줄
```

중국어 글꼴은 Microsoft YaHei, PingFang, Noto Sans CJK를 우선 사용합니다. Linux에서는 CJK 글꼴과 데스크톱 그래픽 환경이 필요합니다. [개발 노트](docs/08-development-boundaries.md)

## 상세 문서

상세 문서는 중국어로 작성되어 있습니다.

| 문서 | 내용 |
| --- | --- |
| [시작, 설정, 데이터](docs/01-startup-settings-data.md) | 기본 디렉터리, 설정, 언어, 테마, 데이터 저장 |
| [라이브러리, 필터, 정리](docs/02-library-collections.md) | 검사, 검색, 즐겨찾기, 태그, 그룹, 일괄 선택 |
| [설치와 프로젝트](docs/03-installation-projects.md) | 에이전트 설치, 복사, 링크, 프로젝트, AGENTS.md |
| [자동 관리와 수납](docs/04-managed-directories.md) | 자동 관리, 복사 수납, 디렉터리 정션 |
| [중복과 삭제](docs/05-duplicates-removal.md) | 중복 위치, 개별 삭제, 정션 정리 |
| [프롬프트와 템플릿](docs/06-prompts-templates.md) | TXT 편집, 템플릿, 초안, 저장 |
| [스킬 가져오기](docs/07-skill-import.md) | 폴더, ZIP, 미리보기, 결과 |
| [수동 인식](docs/09-manual-skill-import.md) | 잘못된 문서 미리보기와 이름·설명 등록 |
| [빌드와 패키징](docs/10-packaging-platforms.md) | Windows 패키징과 다른 플랫폼 빌드 |
