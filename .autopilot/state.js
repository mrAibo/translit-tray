window.STATE =
{
  "schemaVersion": 1,
  "version": 2,
  "slug": "translit-tray",
  "dir": "2026-12-20-translit-tray--wip",
  "title": "Translit Tray — транслит → кириллица в любом окне Windows",
  "mode": "semi",
  "depth": "normal",
  "kind": "task",
  "tier": "T2",
  "strictRouting": true,
  "gateSigned": true,
  "sequentialHost": false,
  "spendLedger": [],
  "isolateTickets": false,
  "briefFile": "2026-12-20-brief.md",
  "memoryFile": "AGENTS.md",
  "memoryOwner": "autopilot",
  "skillDir": "C:\\Users\\crown\\.claude\\skills\\shopfloor",
  "baseCommit": null,
  "startedAt": "2026-12-20T03:22:57+01:00",
  "updatedAt": "2026-12-20T03:29:59+01:00",
  "finishedAt": null,
  "stages": [
    {
      "id": "preflight",
      "status": "done",
      "startedAt": "2026-12-20T03:22:57+01:00",
      "segments": [
        {
          "startedAt": "2026-12-20T03:22:57+01:00",
          "finishedAt": "2026-12-20T03:26:12+01:00"
        }
      ],
      "finishedAt": "2026-12-20T03:26:12+01:00"
    },
    {
      "id": "manifest",
      "status": "done",
      "segments": [
        {
          "startedAt": "2026-12-20T03:26:12+01:00",
          "finishedAt": "2026-12-20T03:26:19+01:00"
        }
      ],
      "startedAt": "2026-12-20T03:26:12+01:00",
      "finishedAt": "2026-12-20T03:26:19+01:00"
    },
    {
      "id": "briefing",
      "status": "skipped",
      "segments": [
        {
          "startedAt": "2026-12-20T03:26:19+01:00",
          "finishedAt": "2026-12-20T03:26:19+01:00"
        }
      ],
      "startedAt": "2026-12-20T03:26:19+01:00",
      "finishedAt": "2026-12-20T03:26:19+01:00",
      "note": "вопросов не потребовалось: бриф однозначен; решения (конфиг, Backspace, '+') записаны как допущения в спеку"
    },
    {
      "id": "spec",
      "status": "done",
      "segments": [
        {
          "startedAt": "2026-12-20T03:26:19+01:00",
          "finishedAt": "2026-12-20T03:29:59+01:00"
        }
      ],
      "startedAt": "2026-12-20T03:26:19+01:00",
      "finishedAt": "2026-12-20T03:29:59+01:00"
    },
    {
      "id": "plan",
      "status": "active",
      "segments": [
        {
          "startedAt": "2026-12-20T03:29:59+01:00",
          "finishedAt": null
        }
      ],
      "startedAt": "2026-12-20T03:29:59+01:00"
    },
    {
      "id": "build",
      "status": "pending"
    },
    {
      "id": "review",
      "status": "pending"
    },
    {
      "id": "final",
      "status": "pending"
    }
  ],
  "requirements": {
    "total": 47,
    "done": 0,
    "inTicket": 47,
    "inSpec": 0,
    "placeholder": 0,
    "deferred": 0,
    "dropped": 0
  },
  "tickets": [
    {
      "id": "01",
      "title": "Каркас, движок транслитерации и конфиг (чистый Rust)",
      "requirements": [
        "R06",
        "R07",
        "R08",
        "R09",
        "R10",
        "R11",
        "R12",
        "R13",
        "R16",
        "R17",
        "R19",
        "R24",
        "R26",
        "R30",
        "R34"
      ],
      "blockedBy": [],
      "wave": 1,
      "zone": [
        "Cargo.toml",
        "src/main.rs",
        "src/engine.rs",
        "src/config.rs",
        ".gitignore"
      ],
      "review": "да — фундамент",
      "model": "обычная",
      "repro": false,
      "testsEdit": null,
      "fingerprint": "62f920d5621403faec6576f80dc9cd955c0d525012070f74bdd761fc41945986",
      "status": "pending",
      "retries": 0,
      "repairs": 0
    },
    {
      "id": "02",
      "title": "Слой Windows: хук, живой ввод, Scroll Lock, трей, single instance, автозапуск",
      "requirements": [
        "R01",
        "R02",
        "R03",
        "R04",
        "R05",
        "R14",
        "R15",
        "R18",
        "R28",
        "R31",
        "R32",
        "R33",
        "R35",
        "R42"
      ],
      "blockedBy": [
        "01"
      ],
      "wave": 2,
      "zone": [
        "src/win/",
        "src/main.rs",
        "Cargo.toml"
      ],
      "review": "да — хук клавиатуры (приватность, риск зависания ввода у пользователя)",
      "model": "сильная",
      "repro": false,
      "testsEdit": null,
      "fingerprint": "0b37144588e9dd56cbcb472011c4ccda377dca9e18eb05057e897129622f78bb",
      "status": "pending",
      "retries": 0,
      "repairs": 0
    },
    {
      "id": "03",
      "title": "Конвертация выделенного, конфиг с перечитыванием, уведомления, замер",
      "requirements": [
        "R20",
        "R21",
        "R22",
        "R23",
        "R25",
        "R26",
        "R27",
        "R29"
      ],
      "blockedBy": [
        "02"
      ],
      "wave": 3,
      "zone": [
        "src/win/",
        "src/main.rs",
        "Cargo.toml"
      ],
      "review": "нет",
      "model": "обычная",
      "repro": false,
      "testsEdit": null,
      "fingerprint": "8fde9abf9172304c375e7fa38a881ec7a3c8b8a8c6468a41ff0b7e8edc8987fd",
      "status": "pending",
      "retries": 0,
      "repairs": 0
    },
    {
      "id": "04",
      "title": "README, чек-лист ручной проверки, CI, скрипт дымовой проверки",
      "requirements": [
        "R36",
        "R37",
        "R38",
        "R39",
        "R40",
        "R41",
        "R43",
        "R44",
        "R45",
        "R46",
        "R47"
      ],
      "blockedBy": [
        "03"
      ],
      "wave": 4,
      "zone": [
        "README.md",
        "docs/",
        ".github/",
        "scripts/"
      ],
      "review": "нет",
      "model": "обычная",
      "repro": false,
      "testsEdit": null,
      "fingerprint": "8280fe698ac7bb03cd275f3a0e4ef08fd516a2a688e13397c5d2c8d465f55e8a",
      "status": "pending",
      "retries": 0,
      "repairs": 0
    }
  ],
  "tests": null,
  "usageEvents": [],
  "budgetTokens": null,
  "debt": {
    "placeholders": [],
    "assumptions": [],
    "emptyEnv": []
  },
  "additions": [],
  "coverage": {
    "found": 15,
    "fixed": 15,
    "deferred": 0,
    "items": []
  },
  "concerns": [],
  "blockingFindings": [],
  "blind": null,
  "beats": [
    "2026-12-20T03:22:57+01:00",
    "2026-12-20T03:25:51+01:00",
    "2026-12-20T03:26:12+01:00",
    "2026-12-20T03:26:19+01:00",
    "2026-12-20T03:27:26+01:00",
    "2026-12-20T03:29:58+01:00",
    "2026-12-20T03:29:59+01:00"
  ],
  "rev": 11,
  "waiting": null,
  "waits": [],
  "log": [
    {
      "t": "2026-12-20T03:22:57+01:00",
      "k": "init"
    },
    {
      "t": "2026-12-20T03:26:12+01:00",
      "k": "stage",
      "id": "manifest",
      "act": "start"
    },
    {
      "t": "2026-12-20T03:26:19+01:00",
      "k": "stage",
      "id": "briefing",
      "act": "skip",
      "note": "вопросов не потребовалось: бриф однозначен; решения (конфиг, Backspace, '+') записаны как допущения в спеку"
    },
    {
      "t": "2026-12-20T03:26:19+01:00",
      "k": "gate",
      "g": "G1",
      "ok": false,
      "open": 47,
      "total": 47
    },
    {
      "t": "2026-12-20T03:26:19+01:00",
      "k": "stage",
      "id": "spec",
      "act": "start"
    },
    {
      "t": "2026-12-20T03:27:26+01:00",
      "k": "tier",
      "v": "T2"
    },
    {
      "t": "2026-12-20T03:27:26+01:00",
      "k": "gate",
      "g": "G1",
      "ok": true,
      "open": 0,
      "total": 47
    },
    {
      "t": "2026-12-20T03:29:58+01:00",
      "k": "gate",
      "g": "G2",
      "ok": true,
      "found": 15,
      "fixed": 15,
      "deferred": 0
    },
    {
      "t": "2026-12-20T03:29:59+01:00",
      "k": "stage",
      "id": "plan",
      "act": "start"
    },
    {
      "t": "2026-12-20T03:29:59+01:00",
      "k": "tickets",
      "n": 4
    },
    {
      "t": "2026-12-20T03:29:59+01:00",
      "k": "gate",
      "g": "G3",
      "ok": true,
      "problems": 0
    }
  ],
  "reqList": [
    {
      "id": "R01",
      "text": "Программа работает в фоне без окна, иконка в трее.",
      "status": "in-ticket"
    },
    {
      "id": "R02",
      "text": "Scroll Lock включает и выключает режим транслита.",
      "status": "in-ticket"
    },
    {
      "id": "R03",
      "text": "Индикаторы: лампочка Scroll Lock на клавиатуре и иконка в трее (серая = выключено, зелёная = включено).",
      "status": "in-ticket"
    },
    {
      "id": "R04",
      "text": "Меню трея: «Включить/выключить транслит», «Конвертировать выделенное», «Открыть настройки», «Автозапуск с Windows» (галочка), «Выход».",
      "status": "in-ticket"
    },
    {
      "id": "R05",
      "text": "Второй запуск программы не создаёт второй экземпляр (single instance).",
      "status": "in-ticket"
    },
    {
      "id": "R06",
      "text": "Горячие клавиши можно переназначить в конфиге: на ноутбуке может не быть Scroll Lock.",
      "status": "in-ticket"
    },
    {
      "id": "R07",
      "text": "Пока режим включён, латинские буквы сразу заменяются кириллицей, как на translit.ru. Многобуквенные сочетания исправляются на лету: s → «с», затем h стирает «с» и печатает «ш», затем ещё h даёт «щ».",
      "status": "in-ticket"
    },
    {
      "id": "R08",
      "text": "Таблица по умолчанию (как на translit.ru): а б в г д е = a b v g d e; ё = yo, jo; ж з = zh, z; и й к л м н о п р с т у ф = i j k l m n o p r s t u f",
      "status": "in-ticket"
    },
    {
      "id": "R09",
      "text": "х ц = h или x, c; ч ш = ch, sh; щ = shh, w",
      "status": "in-ticket"
    },
    {
      "id": "R10",
      "text": "ъ = #; ## → Ъ; ы = y; ь = '; '' → Ь; э = je; ю = yu, ju; я = ya, ja, q",
      "status": "in-ticket"
    },
    {
      "id": "R11",
      "text": "+ — разделитель: s+h → «сх», j+o → «йо»; сам + не печатается.",
      "status": "in-ticket"
    },
    {
      "id": "R12",
      "text": "Регистр сохраняется: Privet → «Привет», Zh/ZH → «Ж».",
      "status": "in-ticket"
    },
    {
      "id": "R13",
      "text": "Цифры, пробелы, знаки препинания и все остальные символы проходят без изменений.",
      "status": "in-ticket"
    },
    {
      "id": "R14",
      "text": "Буква берётся из символа, который выдаёт текущая раскладка, а не из скан-кода. У пользователя бывает немецкая раскладка QWERTZ: клавиша с надписью Z должна давать «з», а не «ы».",
      "status": "in-ticket"
    },
    {
      "id": "R15",
      "text": "Комбинации с Ctrl, Alt и Win (Ctrl+C, Alt+Tab, Win+…) проходят без изменений и в режиме транслита.",
      "status": "in-ticket"
    },
    {
      "id": "R16",
      "text": "Backspace стирает последний напечатанный символ, и буфер сочетаний остаётся корректным: s, h, Backspace, h даёт «ш», а не «сш».",
      "status": "in-ticket"
    },
    {
      "id": "R17",
      "text": "Буфер сочетаний сбрасывается при клике мышью, смене активного окна, стрелках, Home/End, Enter, Tab и Esc.",
      "status": "in-ticket"
    },
    {
      "id": "R18",
      "text": "Программа не ловит собственные отправленные нажатия (никаких зацикливаний).",
      "status": "in-ticket"
    },
    {
      "id": "R19",
      "text": "Примеры для приёмки (вводится → должно получиться): privet → привет; shhuka → щука; wuka → щука; Zhenya → Женя; ob#yom → объём; s+hema → схема; jolka → ёлка; mjaso → мясо; den' → день; qbloko → яблоко; je → э; Moskva 2026! → Москва 2026!",
      "status": "in-ticket"
    },
    {
      "id": "R20",
      "text": "Горячая клавиша по умолчанию Shift+Scroll Lock (настраивается; не Ctrl+Scroll Lock — на многих клавиатурах это Break): выделенный латинский текст заменяется кириллицей по той же таблице.",
      "status": "in-ticket"
    },
    {
      "id": "R21",
      "text": "Работает через буфер обмена: копирует выделение, конвертирует, вставляет. Прежнее содержимое буфера обмена восстанавливается после вставки.",
      "status": "in-ticket"
    },
    {
      "id": "R22",
      "text": "Ничего не выделено: ничего не меняется, буфер обмена пользователя не портится.",
      "status": "in-ticket"
    },
    {
      "id": "R23",
      "text": "Тот же пункт есть в меню трея.",
      "status": "in-ticket"
    },
    {
      "id": "R24",
      "text": "Один файл конфигурации рядом с exe или в %APPDATA%\\translit-tray\\ (выбрать и задокументировать): горячие клавиши и таблица замен.",
      "status": "in-ticket"
    },
    {
      "id": "R25",
      "text": "Таблицу можно править вручную; после «Открыть настройки» и сохранения изменения применяются без перезапуска (или по пункту меню «Перечитать настройки»).",
      "status": "in-ticket"
    },
    {
      "id": "R26",
      "text": "Ошибка в конфиге не роняет программу: работает таблица по умолчанию, в трее появляется уведомление, что конфиг не прочитан и почему.",
      "status": "in-ticket"
    },
    {
      "id": "R27",
      "text": "Задержка обработки одной клавиши — не больше 1 мс на обычном ПК (замерить и указать в отчёте, а не обещать).",
      "status": "in-ticket"
    },
    {
      "id": "R28",
      "text": "Обработчик клавиатурного хука не делает тяжёлой работы и ввода-вывода: Windows снимает слишком медленные хуки.",
      "status": "in-ticket"
    },
    {
      "id": "R29",
      "text": "Память в покое — около 10 МБ или меньше, exe — несколько МБ, без рантаймов и установщика (один .exe).",
      "status": "in-ticket"
    },
    {
      "id": "R30",
      "text": "Без лишних зависимостей: крейт windows/windows-sys для Win32, минимум остального.",
      "status": "in-ticket"
    },
    {
      "id": "R31",
      "text": "Программа ничего не пишет на диск и не отправляет в сеть из того, что печатает пользователь. Никаких логов нажатий, даже в отладочной сборке по умолчанию.",
      "status": "in-ticket"
    },
    {
      "id": "R32",
      "text": "Поля ввода пароля: по возможности не трогать (если окно сообщает, что это пароль). Если надёжно определить нельзя, честно описать в README.",
      "status": "in-ticket"
    },
    {
      "id": "R33",
      "text": "Без прав администратора. Известное ограничение Windows (UIPI): в окна, запущенные от администратора, ввод не проходит. Описать в README обходной путь: запуск программы от администратора через Планировщик заданий.",
      "status": "in-ticket"
    },
    {
      "id": "R34",
      "text": "Движок транслитерации — отдельный модуль без Win32: чистый Rust, покрыт unit-тестами (вся таблица, все примеры из R02, регистр, +, Backspace, сброс буфера). Тесты движка запускаются на любой ОС, включая Linux.",
      "status": "in-ticket"
    },
    {
      "id": "R35",
      "text": "Слой Windows (хук, трей, SendInput, буфер обмена) отделён от движка.",
      "status": "in-ticket"
    },
    {
      "id": "R36",
      "text": "CI (GitHub Actions, windows-latest): cargo build --release, cargo test, cargo clippy -- -D warnings.",
      "status": "in-ticket"
    },
    {
      "id": "R37",
      "text": "README на русском: установка, горячие клавиши, таблица, конфиг, автозапуск, ограничения (окна администратора, антивирусы, приложения, где Scroll Lock занят, например Excel).",
      "status": "in-ticket"
    },
    {
      "id": "R38",
      "text": "Чек-лист ручной проверки на Windows: Блокнот, Word, Chrome, Telegram Desktop, окно консоли, поле поиска в Пуске.",
      "status": "in-ticket"
    },
    {
      "id": "R39",
      "text": "Чего в этой сборке нет: обратного направления (кириллица → латиница); других схем транслитерации (ГОСТ, ISO 9); версий для Linux и macOS; установщика (MSI) и цифровой подписи exe — только описать в README, что SmartScreen/Defender может пр…",
      "status": "in-ticket"
    },
    {
      "id": "R40",
      "text": "Не использовать платные API, секреты и сеть.",
      "status": "in-ticket"
    },
    {
      "id": "R41",
      "text": "Не утверждать, что всё работает на Windows, если проверка шла только в Linux-контейнере: в отчёте отдельно указать, что проверено автоматически (движок, сборка, CI на windows-latest), а что нужно проверить руками на реальной машине.",
      "status": "in-ticket"
    },
    {
      "id": "R42",
      "text": "Глобальный хук клавиатуры антивирус может принять за кейлоггер. Код должен быть открытым и простым, чтобы это было видно; ничего не прятать и не обфусцировать.",
      "status": "in-ticket"
    },
    {
      "id": "R43",
      "text": "CI зелёный на windows-latest; все примеры из R02 проходят в unit-тестах движка.",
      "status": "in-ticket"
    },
    {
      "id": "R44",
      "text": "Один .exe запускается без прав администратора, сидит в трее, Scroll Lock переключает режим, лампочка и иконка показывают состояние.",
      "status": "in-ticket"
    },
    {
      "id": "R45",
      "text": "В Блокноте и Chrome живой ввод даёт результаты из таблицы примеров; Shift+Scroll Lock конвертирует выделенное и восстанавливает буфер обмена.",
      "status": "in-ticket"
    },
    {
      "id": "R46",
      "text": "README описывает всё, включая ограничения. Всё непроверенное на реальной Windows перечислено в отчёте отдельным списком.",
      "status": "in-ticket"
    },
    {
      "id": "R47",
      "text": "Язык: Rust. ОС: Windows 10/11 x64. Главное: работает быстро, работает везде, не мешает.",
      "status": "in-ticket"
    }
  ],
  "gates": {
    "G1": {
      "ok": true,
      "at": "2026-12-20T03:27:26+01:00",
      "open": 0,
      "total": 47
    },
    "G2": {
      "ok": true,
      "at": "2026-12-20T03:29:58+01:00",
      "found": 15,
      "fixed": 15,
      "deferred": 0
    },
    "G3": {
      "ok": true,
      "at": "2026-12-20T03:29:59+01:00",
      "problems": 0
    }
  },
  "result": null,
  "gateMark": "08c49af74640208ff486f35bf45d6f6645ad9007c5c097c4c37b8dc518dff131",
  "skillVersion": "2.8.0",
  "spend": {
    "byRole": {},
    "byModel": {},
    "byTicket": {}
  },
  "history": [],
  "logFailures": 0,
  "planContractDigest": "a8db61dc636e7d2ad102f120e204512cd2e29fde896268a3b8174d29e8b652d9",
  "planValidationDigest": "c0cd5fba44ee805e34e11070564818acaa21efd46f4afaacb9d3eae1b08d129e"
}
