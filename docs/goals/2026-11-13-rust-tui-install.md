# Goal: install the ready Rust TUI candidate for the existing TS backend

Status: blocked
Source: user-approved install-only plan, 2026-11-13
Last updated: 2026-11-13

## Objective and source

Установить **готовые** Linux x64 patched OpenCode TUI host, совместимый Rust
`oc2` и существующий plugin отдельно от штатных бинарников; подключить Rust UI
к существующему TS backend. Объяснить, где лежат файлы и как вернуться к
штатному TS OpenCode. Установка не означает пересборку отсутствующего host.

Пользователь после install-only плана одобрил: «Реализовать, жду резуььтат и
поясмнеие где чо лежит и как обратно если что переключится на дефолт опенкод ts.
делай копию плана в цель». Путь/URL недостающего patched host не предоставлен.
Этот документ сохраняет весь утверждённый план, а не разрешает расширение scope.

Источники реализации и исторической qualification:
[completed implementation goal](2026-11-12-rust-tui-opencode-plugin.md),
[plugin](../../plugins/oc2-rust-tui/README.md),
[pinned host recipe](../../plugins/oc2-rust-tui/upstream/README.md).
Старая complete-цель остаётся исторической и не переоткрывается. Её результаты
не являются текущей installation qualification. Применяются
[TEST_PLAN](../TEST_PLAN.md), [SECURITY](../SECURITY.md) и `AGENTS.md`.

## Execution Directive

Complete the frozen Required Outcomes using the listed Change Envelope and
Primary Evidence. Work on the smallest unresolved outcome. Do not add
requirements from reviews, tests, tools, speculative risks, or optional source
text. Finish when every required outcome is resolved and affected constraints
remain satisfied. Stop substantive work at a proven external blocker, an
approved budget boundary, or when no remaining in-scope action has a falsifiable
expected result; record the exact evidence and smallest unlock.

## Frozen Contract

### Required Outcomes

- R1: Сохранить утверждённый install-only план в отдельную repo goal.
  - Source: «делай копию плана в цель».
  - Acceptance: этот файл содержит план, ограничения, фактический статус,
    evidence, blocker и следующий шаг без зависимости от диалога.
  - Primary evidence: этот файл, `git diff --check` и scoped Sol review.
  - Status: verified
  - Evidence: копия плана создана до действий по установке; doc whitespace/link
    checks ниже выполнены. Scoped Sol review 2026-11-13: PASS документа/плана,
    без блокирующих замечаний; это не PASS установки.
- R2: Разместить готовые проверяемые артефакты в отдельном user-local bundle.
  - Source: approved plan, steps 1–2.
  - Acceptance: новый bundle содержит оба бинарника, полный настоящий plugin,
    checksums/provenance и существующие licenses/notices; hashes копий совпадают
    с входными. Штатные бинарники неизменны.
  - Primary evidence: наличие полных входов, проверка provenance и SHA256,
    manifest/hashes установленного bundle.
  - Status: blocked
  - Evidence: текущий known-path probe ниже подтвердил отсутствие hook-enabled
    host в известных местах; адрес нового артефакта не дан. Bundle не создавался.
- R3: Изолированно квалифицировать именно устанавливаемую пару и plugin.
  - Source: approved plan, step 3 and done criteria.
  - Acceptance: нужные actual-binary cases проходят последовательно с
    loopback-only bwrap; один Rust child, TS history identity, controls,
    terminal restoration и cleanup/no orphan проверены harness. Plugin в bundle
    byte-identical тестируемым repo `package.json` и всем `src/`.
  - Primary evidence: команды functional harness в шаге 3, results и hashes
    тех же установленных бинарников.
  - Status: blocked
  - Evidence: зависит от R2; текущих запусков harness нет.
- R4: Дать точные пути, безопасные инструкции активации и возврата к stock.
  - Source: пользовательское «где чо лежит и как обратно»; approved plan, steps 4–5.
  - Acceptance: planned/actual пути различены; активация только оператором после
    qualification, через подтверждённый explicit TS endpoint; `/exit` отличён
    от запуска исходного официального ELF; нет изменений DB/config/service.
  - Primary evidence: раздел «Активация и возврат» и scoped Sol review.
  - Status: verified
  - Evidence: инструкции сохранены ниже; scoped Sol review 2026-11-13 принял
    operator-only explicit-server activation и stock rollback без замечаний.
- R5: Подтвердить live-подключение к существующему TS backend.
  - Source: approved objective, step 5.
  - Acceptance: оператор подтверждает здоровый действующий сервис с совместимым
    qualified 2.2.7 public API; Rust UI открывает существующую TS session,
    `/exit` возвращает stock UI без перезапуска backend.
  - Primary evidence: явное наблюдение оператора после R2/R3; endpoint/auth
    использует только оператор, не передаёт агенту.
  - Status: blocked
  - Evidence: R2/R3 не выполнены; endpoint/health/API confirmation и live
    наблюдения нет. Ни staged, ни isolated-qualified, ни live activated не заявлены.

### Constraints / non-goals

- Только установка готовых входов. Нет product builds, unsolicited bugfix,
  runtime/crates/plugin changes, другой версии/latest-release экспериментов,
  Web UI/feature/high-Hz parity или повторного архитектурного исследования.
- Не заменять `~/.opencode/bin/opencode` и `~/.cargo/bin/oc2`, не менять активный
  config, shell init, daemon/owner/locks/DB. TS остаётся единственным владельцем
  sessions/tools/models/config/storage/permissions. Hook нужен TUI host, а не
  замене backend. Копирование ELF не обновляет работающий runtime.
- Non-root; без sudo, system packages, shell wrapper, global Node/npm install,
  symlink overwrite, config/credentials/service.json/auth/env dumps, интерактивного
  запуска клиента агентом и paid generation. Не искать по всему HOME.
- Permissions действуют и для утверждённого user-local пути; запрет не обходить.
  Не создавать неполный/пустой bundle для имитации прогресса.
- Тесты только в разрешённом disk TMPDIR
  `/home/stfu/.cache/opencode-tmp/opencode`, с обязательной kernel-enforced
  loopback-only изоляцией обоих процессов. Namespace failure — blocker, не
  повод ослаблять стенд. Не компилировать decoder без готовых product inputs.
- Cargo gates/builds не нужны без source changes и не разрешены этим планом.
  Если отдельно разрешены: один Cargo owner, четыре jobs/threads последовательно;
  без удаления target, `cargo clean` или override `CARGO_TARGET_DIR`.
- Не коммитить/пушить без запроса. Сохранять чужие изменения. No DB migration/reset.

## Change Envelope

- Сейчас: только этот новый goal с install/rollback инструкциями и текущим
  evidence; не создавать root `GOAL.md`, task journal или дублирующий guide.
- После получения полных входов: **новый**, никогда не перезаписываемый
  `/home/stfu/.local/opt/oc2-rust-tui/v227-candidate/`; synthetic test output
  вне worktree. Неожиданное существование bundle — stop, а не overwrite/merge.
- Прямые consumers: operator, TS composite-plugin loader и plugin child spawn
  через наследуемый `PATH`. Ни `.local/opencode`, ни completed goal не менять.
- Запрещены новые daemon/backend/framework/wrapper, dependencies и source rebuild.

## Копия утверждённого плана

### 1. Получить готовые входы, не пересобирать

Нужен historical hook-enabled Linux x64 `opencode` с подтверждёнными
provenance/SHA256. Stock 2.2.7 не содержит требуемый awaited lifecycle hook и
не является substitute. Не скачивать произвольный latest. Нет входа — stop;
минимальный unlock: путь/ссылка на готовый артефакт или восстановление оригинала.
Отдельно одобренная репродукция существующего pinned recipe — другая задача,
не действие внутри install-only approval.

Первый Rust candidate — существующий `target/release/oc2`. Отличный historical
hash сам по себе не доказывает несовместимость. Если соответствующие isolated
checks не проходят, stop и запрос готового совместимого Rust artifact, а не
несогласованная пересборка/правка. `~/.cargo/bin/oc2` не подставлять: по RECON
private marker в нём отсутствует; plugin запускает `oc2 __opencode-tui` через PATH.

### 2. Stage отдельный полный bundle

Только после наличия обоих входов, с проверкой копий:

```text
/home/stfu/.local/opt/oc2-rust-tui/v227-candidate/   # PLANNED, не установлен
  bin/opencode                                  # patched TUI host
  bin/oc2                                       # compatible Rust child
  plugin/package.json                           # настоящий composite package
  plugin/src/                                   # весь src/, не fixture
  checksums/provenance                           # фактические входы, pins, SHA256
  licenses/                                     # существующие notices, см. ниже
```

`package.json` + **весь** `src/` (включая `tui.ts`, `protocol.ts`, `projection.ts`)
нужны вместе. Server export — no-op; фактический UI entry — `src/tui.ts`.
Host предоставляет Plugin/effect, client import type-only; npm/bun install не нужен.
Сохранить MIT и `LICENSE-AGPL-3.0-or-later`,
[`crates/oc/THIRD_PARTY_NOTICES.md`](../../crates/oc/THIRD_PARTY_NOTICES.md),
referenced adapters/TUI third-party/provenance/embedded licenses и существующие
host/OpenTUI MIT notices. Не заменять состав одной MIT-лицензией, не делать новый
license audit/relabel. Сверить SHA256 обоих бинарников после копирования и
byte-identity staged plugin с repo version, которую монтирует harness.

### 3. Проверить без пользовательского сервиса

Только когда входы полны и namespace prerequisites доступны. Для текущего
отличающегося Rust hash нужны **все восемь** существующих cases; для точной
historical пары достаточно новых `basic lifecycle` с опорой на прежнее evidence.
Запуски последовательны, с теми бинарниками, которые останутся в bundle.
Изменение бинарника/plugin после теста требует актуального evidence.

**Плановые команды, сейчас НЕ выполнены** (из корня repo в отдельной test shell;
TMPDIR — разрешённый owned disk scratch; при первой ошибке stop и диагностика,
без слепого retry):

```sh
export TMPDIR=/home/stfu/.cache/opencode-tmp/opencode
BUNDLE="$HOME/.local/opt/oc2-rust-tui/v227-candidate"
CHECK=$(mktemp -d "${TMPDIR:?}/oc2-install-check.XXXXXX") || exit 1
rustc --edition=2024 -D warnings plugins/oc2-rust-tui/test/fixture/screen.rs -o "$CHECK/screen" || exit 1
for case in basic tools selection history controls unsupported lifecycle parent-loss; do
  python3 plugins/oc2-rust-tui/test/functional.py \
    --opencode "$BUNDLE/bin/opencode" --oc2 "$BUNDLE/bin/oc2" \
    --screen "$CHECK/screen" --case "$case" || exit 1
done
sha256sum "$BUNDLE/bin/opencode" "$BUNDLE/bin/oc2"
git diff --check
```

Для точной historical пары меняется только список cases на `basic lifecycle`.
Harness использует actual plugin, private HOME/XDG, synthetic loopback provider,
UID-preserving bwrap user/PID/net namespaces; не пользовательские service/config
или credentials. Нет полной Cargo gate, product build или manual UI launch.

### 4. Активация и возврат — только оператором

После R2/R3 оператор **добавляет один элемент**, сохраняя прочие plugins/fields,
в выбранный effective **TS** `opencode.json(c)`, не native config и не `cli.json`:

```json
{"plugins":["/home/stfu/.local/opt/oc2-rust-tui/v227-candidate/plugin"]}
```

Это fragment для merge, не команда замены файла. Агент config не читает/не пишет.
Оператор подтверждает здоровье реального существующего TS service и совместимость
с qualified 2.2.7 public API. Endpoint/auth использует прямо, не извлекает/не
печатает для агента. При отсутствии подтверждения/endpoint/auth оставаться только
staged/isolated-qualified, без fallback на managed discovery.

Первое live-подключение **только** `opencode --server <operator-provided-local-TS-endpoint>`.
Пример для оператора, НЕ выполнен; `TS_ENDPOINT` задаёт сам оператор локально:

```sh
BUNDLE="$HOME/.local/opt/oc2-rust-tui/v227-candidate"
env PATH="$BUNDLE/bin:$PATH" OPENCODE_DISABLE_AUTOUPDATE=true \
  "$BUNDLE/bin/opencode" --server "${TS_ENDPOINT:?confirm a local TS endpoint first}"
```

`bin/` первым в PATH требуется именно для правильного Rust child; исходные ELF
не меняются. Однокомандный `env` не правит shell init/глобальный PATH.
Explicit `--server` resolver возвращает endpoint без managed service handle.
Bare `opencode` поддерживается существующим harness, но **не является no-restart
attach**: pinned `default.ts` вызывает `resolve(mismatch: "replace")` до plugin;
`service.ensure` может SIGTERM/KILL при version mismatch или повторных health
timeouts. `OPENCODE_DISABLE_AUTOUPDATE=true` не предотвращает этот restart.
Не заменять daemon ради client-side hook и не обещать безопасность bare launch.

Возврат после будущей активации:

1. `/exit` в Rust UI возвращает **stock UI текущего candidate host**, не меняет
   его ELF на официальный OpenCode и не отменяет backend work.
2. Удалить **только добавленный** plugin element из того же effective TS config,
   сохранив другие plugins/fields. Завершить candidate UI обычным способом.
3. Убрать только candidate PATH/auto-update override, если оператор сделал их
   постоянными. Пример `env` выше заканчивает override с процессом.
4. Полный штатный TS-клиент — исходный `/home/stfu/.opencode/bin/opencode` с
   plugin removed и без candidate override. Для сохранения существующего сервиса
   оператор может использовать его с тем же подтверждённым `--server` endpoint.
   Обычный запуск без `--server` подчиняется штатному managed lifecycle; это не
   гарантия отсутствия restart. Агент его не запускает.

DB reset/migration, удаление locks, откат `~/.cargo/bin/oc2` и переустановка stock
не нужны: их план не меняет. Удалять неактивный bundle для переключения не нужно.
**Сейчас** эта задача ничего не активировала: откатывать plugin/PATH/service
изменения этой задачи не требуется.

### 5. Done criteria и честный статус

R2: полные копии и hashes; R3: appropriate isolated tests, один child, TS history
identity, controls и cleanup/no orphan; R5: оператор увидел Rust UI на существующей
TS session и возврат `/exit`. До manual observation нельзя писать «live activated».
Даже isolated PASS — не whole-product READY, не Web UI или perceptual/high-Hz parity.

## Current State / evidence

Baseline implementation HEAD: `5f906f289ebe19bbcfff0296228a1d134870dd5c`.
Начальные `git rev-parse HEAD`, `git status --short`, `git diff --stat`,
`git diff --cached --stat` выполнены заново: HEAD совпал, status/diff пусты.
Фактически создан только этот goal; bundle, activation и decoder не создавались.

Переданное RECON evidence (не выдавать за новые functional tests):

| Вход | Точный путь / SHA256 / состояние |
| --- | --- |
| Stock host, не candidate | `/home/stfu/.opencode/bin/opencode`; `589253d36810f21217edd51545cd435b328cdc3cf4f451fbe0cce6f88afcf5e1`; stock 2.2.7, нет awaited hook |
| Локальный Rust candidate | `/home/stfu/ai/agent-frameworks/oc/target/release/oc2`; `0f5740ac3539999afc2ccaab9f36370cc140cee480480c7c43f7db05b8958cef`; executable, marker `__opencode-tui` есть, compatibility не доказана |
| Rust в текущем PATH | `/home/stfu/.cargo/bin/oc2`; `1df3117e900da856d3dc4e43a714829edf993e954df54e25871c34cd8d3ec226`; marker отсутствует, не использовать |
| Historical qualified Rust | `393680cea4d60ede9a51126b42e7daa93bc6e07be722e65638bb5fd8e4ec1ba8`; historical `/home/opencode/ai/oc/target/release/oc2` и `/home/opencode/.cache/opencode-tmp/opencode/rust-tui-plugin-v227/artifacts/oc2`; `/home/opencode` отсутствует, translated scratch `artifacts/oc2`/`provenance.json` также не найдены |
| Нужный historical patched host | `a33a0538a700e72889255b50890fc0e369839f06ed101ada56b3c67adfadf1f0`; `source/packages/cli/dist/cli-linux-x64/bin/opencode` под historical `/home/opencode/.cache/opencode-tmp/opencode/rust-tui-plugin-v227` и аналогичным `/home/stfu/.cache/opencode-tmp/opencode/rust-tui-plugin-v227` отсутствует |

Host provenance: OpenCode `fedc6f208aa2bd54c1019227214568083f6380ad` (v2.2.7),
OpenTUI `9a09079c0c7ad0fb2d55404f66a5c453204328dd`, **оба** repo patches из
`plugins/oc2-rust-tui/upstream/`. Это TUI-only dev ELF, не official release и не
qualified Web UI. RECON bounded TMPDIR discovery не нашёл host; это не доказательство
его отсутствия везде. Нового artifact location нет. Наличие bwrap/unshare/rustc/
python3/sha256sum/install/ip было проверено RECON; namespaces не упражнялись.

Текущая узкая revalidation после создания goal (2026-11-13, из корня repo):

```sh
for candidate in \
  /home/opencode \
  /home/opencode/.cache/opencode-tmp/opencode/rust-tui-plugin-v227/source/packages/cli/dist/cli-linux-x64/bin/opencode \
  /home/stfu/.cache/opencode-tmp/opencode/rust-tui-plugin-v227/source/packages/cli/dist/cli-linux-x64/bin/opencode \
  /home/stfu/.cache/opencode-tmp/opencode/rust-tui-plugin-v227/artifacts/oc2 \
  /home/stfu/.cache/opencode-tmp/opencode/rust-tui-plugin-v227/artifacts/provenance.json \
  /home/stfu/.local/opt/oc2-rust-tui/v227-candidate; do
  if test -e "$candidate" || test -L "$candidate"; then
    printf 'PRESENT %s\n' "$candidate"
  else
    printf 'MISSING %s\n' "$candidate"
  fi
done
/usr/bin/sha256sum /home/stfu/.opencode/bin/opencode /home/stfu/ai/agent-frameworks/oc/target/release/oc2 /home/stfu/.cargo/bin/oc2
```

Presence probe: exit 0, **все шесть путей MISSING**. Hash command: exit 0,
три SHA256 совпали с первыми тремя строками таблицы. Ни один продукт не запускался.
Первый вариант probe использовал zsh-special переменную `path`: все MISSING
были напечатаны, но последующий поиск `sha256sum` завершился exit 127 из-за
изменённого PATH только в дочерней shell. Исправленный probe выше и отдельный
абсолютный hash command успешны; ошибка shell не выдана за product PASS.

Blocker R2/R3/R5: проверены точные известные места, а не весь HOME; host не
найден, нового адреса нет. Stock не подходит, source rebuild не разрешён, Rust
compatibility без host не проверить. Поэтому никакого staging/decoder/tests/live
не было; approved install-действий для дальнейшего прогресса сейчас нет.

Doc-only checks: `git diff --check` — exit 0, без diagnostics;
`git diff --no-index --check -- /dev/null docs/goals/2026-11-13-rust-tui-install.md`
— exit 1 (новый nonempty файл отличается от `/dev/null`, whitespace diagnostics
нет; no-index подразумевает exit-code на diff). Read-only Python check шести
relative Markdown links — exit 0, `PASS: 6 relative Markdown links exist`.
`git status --short` показывает только новый goal; tracked/cached diff пусты.
`check_docs.py`/Cargo/Clippy/full gate не запускались: examples/source baselines
и runtime не менялись. Проверка doc — не binary compatibility/namespace/live PASS.

## Current Checkpoint

- Closes: следующим checkpoint — R2; R1/R4 закрыты, установка не принята.
- Smallest next action: ожидать от родителя готовый host с точным адресом и
  provenance/SHA. До внешнего входа product work остановлен.
- Expected evidence: доступный готовый hook-enabled Linux x64 host, проверенный
  по provenance/SHA; затем stage по шагу 2 и isolated checks по шагу 3.
- Stop if: нет готового host; никаких decoder builds/tests/staging/whole-HOME search.
- Smallest unlock: родитель получает путь/URL с provenance/SHA готового historical
  hook-enabled host либо его восстановленный оригинал. Альтернатива — отдельное
  approval воспроизведения pinned recipe, вне текущего install-only scope.

## Material Decisions / Checkpoint History

- 2026-11-13: план скопирован до install-действий. Установка разрешена, пересборка
  отсутствующего patched host — нет. Исходный foreign diff пуст; старую цель не меняем.
- 2026-11-13: plan review Sol уже закрыл live-restart/license findings через
  explicit-server manual activation и сохранение AGPL/notices; это не подтверждает
  наличие бинарников, совместимость или текущий результат установки.
- 2026-11-13: known-path probe вернул шесть MISSING, hashes существующих ELF
  совпали с RECON. R2/R3/R5 заблокированы; bundle не создавали, сборок/тестов нет.
- 2026-11-13: scoped Sol review фактического нового goal: PASS, findings нет.
  R1/R4 verified, overall blocked; reviewer подтвердил именно такой status
  closeout, не installation/live qualification.

## Completion

Not complete: **blocked**. R1/R4 verified; R2/R3/R5 blocked по missing host.
Создан только `docs/goals/2026-11-13-rust-tui-install.md`; planned bundle
`/home/stfu/.local/opt/oc2-rust-tui/v227-candidate/` отсутствует. Stock/Rust ELF,
config/service/DB не менялись, текущий результат не требует переключения назад.
Команды/evidence перечислены выше; functional/namespace/live checks не запускались.
Sol принял doc/install-only план, без блокирующих замечаний. Diff остаётся внутри
change envelope: только новый goal, foreign tracked/cached diff пуст.
Минимальный unlock — готовый host с provenance/SHA и точным путём/URL; отдельно
одобренная репродукция pinned recipe требует нового разрешения вне install-only.
