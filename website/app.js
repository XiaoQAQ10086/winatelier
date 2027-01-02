(() => {
  'use strict';

  // ---------------- Theme (System + Manual Toggle) ----------------
  const root = document.documentElement;
  const themeBtn = document.getElementById('theme-toggle');
  const savedTheme = localStorage.getItem('wa-theme');
  const prefersDark = window.matchMedia('(prefers-color-scheme: dark)');

  function applyTheme(theme) {
    root.setAttribute('data-theme', theme);
    const metaLight = document.querySelector('meta[name="theme-color"][media*="light"]');
    const metaDark = document.querySelector('meta[name="theme-color"][media*="dark"]');
    if (metaLight && metaDark) {
      metaLight.content = theme === 'dark' ? '#0b0d12' : '#f6f7f9';
      metaDark.content = theme === 'dark' ? '#0b0d12' : '#f6f7f9';
    }
  }

  applyTheme(savedTheme || (prefersDark.matches ? 'dark' : 'light'));

  prefersDark.addEventListener('change', (e) => {
    if (!localStorage.getItem('wa-theme')) {
      applyTheme(e.matches ? 'dark' : 'light');
    }
  });

  if (themeBtn) {
    themeBtn.addEventListener('click', () => {
      const next = root.getAttribute('data-theme') === 'dark' ? 'light' : 'dark';
      localStorage.setItem('wa-theme', next);
      applyTheme(next);
    });
  }

  // ---------------- Toast Notification ----------------
  const toastEl = document.getElementById('toast');
  let toastTimer = null;

  function showToast(msg) {
    if (!toastEl) return;
    toastEl.textContent = msg;
    toastEl.classList.add('is-visible');
    toastEl.setAttribute('aria-hidden', 'false');
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => {
      toastEl.classList.remove('is-visible');
      toastEl.setAttribute('aria-hidden', 'true');
    }, 2200);
  }

  // ---------------- Copy Buttons (Baidu Code / SHA-256) ----------------
  let currentLang = localStorage.getItem('wa-lang') || 'zh';

  document.querySelectorAll('[data-copy]').forEach((btn) => {
    btn.addEventListener('click', async () => {
      const text = btn.getAttribute('data-copy') || '';
      try {
        await navigator.clipboard.writeText(text);
      } catch {
        const ta = document.createElement('textarea');
        ta.value = text;
        ta.style.position = 'fixed';
        ta.style.opacity = '0';
        document.body.appendChild(ta);
        ta.select();
        document.execCommand('copy');
        document.body.removeChild(ta);
      }
      const msg = currentLang === 'en'
        ? (btn.getAttribute('data-toast-en') || `Copied: ${text}`)
        : (btn.getAttribute('data-toast-zh') || `已复制：${text}`);
      showToast(msg);
    });
  });

  // ---------------- Navbar Download Popover ----------------
  const dlTrigger = document.getElementById('nav-dl-trigger');
  const dlPopover = document.getElementById('nav-dl-popover');

  function setPopover(open) {
    if (!dlTrigger || !dlPopover) return;
    dlTrigger.setAttribute('aria-expanded', String(open));
    dlPopover.classList.toggle('is-open', open);
    dlPopover.setAttribute('aria-hidden', String(!open));
  }

  if (dlTrigger && dlPopover) {
    dlTrigger.addEventListener('click', (e) => {
      e.stopPropagation();
      setPopover(!dlPopover.classList.contains('is-open'));
    });

    document.addEventListener('click', (e) => {
      if (!dlPopover.contains(e.target) && e.target !== dlTrigger) {
        setPopover(false);
      }
    });

    document.addEventListener('keydown', (e) => {
      if (e.key === 'Escape') setPopover(false);
    });
  }

  // ---------------- Showcase Video & Interactive Chapters ----------------
  const video = document.getElementById('promo-video');
  const playOverlay = document.getElementById('video-play-btn');
  const chapterBtns = Array.from(document.querySelectorAll('.chapter-btn'));

  function setActiveChapter(timeSec) {
    let active = chapterBtns[0];
    for (const btn of chapterBtns) {
      const start = parseFloat(btn.getAttribute('data-seek') || '0');
      if (timeSec >= start - 0.5) active = btn;
    }
    chapterBtns.forEach((b) => b.classList.toggle('is-active', b === active));
  }

  if (video && playOverlay) {
    playOverlay.addEventListener('click', () => {
      video.play().catch(() => {});
    });

    video.addEventListener('play', () => {
      playOverlay.classList.add('is-hidden');
    });

    video.addEventListener('ended', () => {
      playOverlay.classList.remove('is-hidden');
    });

    video.addEventListener('timeupdate', () => {
      setActiveChapter(video.currentTime);
    });

    chapterBtns.forEach((btn) => {
      btn.addEventListener('click', () => {
        const sec = parseFloat(btn.getAttribute('data-seek') || '0');
        video.currentTime = sec;
        playOverlay.classList.add('is-hidden');
        video.play().catch(() => {});
        setActiveChapter(sec);
      });
    });
  }

  // ---------------- Segmented Tabs with Sliding Indicator ----------------
  const indicator = document.getElementById('seg-indicator');
  const tabs = Array.from(document.querySelectorAll('.seg-tab'));
  const panels = Array.from(document.querySelectorAll('.feature-panel'));

  function moveIndicator(tab) {
    if (!indicator || !tab) return;
    indicator.style.width = `${tab.offsetWidth}px`;
    indicator.style.transform = `translateX(${tab.offsetLeft}px)`;
  }

  function activateTab(tab) {
    const id = tab.getAttribute('data-tab');
    tabs.forEach((t) => {
      const on = t === tab;
      t.classList.toggle('is-active', on);
      t.setAttribute('aria-selected', String(on));
    });
    panels.forEach((p) => {
      const on = p.getAttribute('data-panel') === id;
      p.hidden = !on;
      p.classList.toggle('is-active', on);
    });
    moveIndicator(tab);
  }

  tabs.forEach((t) => t.addEventListener('click', () => activateTab(t)));
  window.addEventListener('resize', () => {
    const active = tabs.find((t) => t.classList.contains('is-active'));
    moveIndicator(active);
  });

  // ---------------- Bilingual ZH / EN Switcher ----------------
  const EN = {
    'nav.demo': 'Demo',
    'nav.features': 'Features',
    'nav.principles': 'Portability',
    'nav.download': 'Download',
    'nav.get': 'Download',
    'dl.choose': 'Choose a Cloud Mirror (V 0.2.0 Preview)',
    'dl.quark': 'Quark Drive',
    'dl.quark_sub': 'Fast direct mirror · 9.43 MB',
    'dl.baidu': 'Baidu Netdisk',
    'dl.baidu_sub': 'Access code: 1234 (auto-filled)',
    'dl.pwd_short': 'Code 1234',
    'hero.pill': 'Open Source · Single Portable EXE · Windows 10 / 11 x64',
    'hero.title': 'All-in-One Windows Performance<br />&amp; System Control Suite',
    'hero.sub': 'Process scheduling, native kernel memory cleaning, deep uninstaller, system managers, version-safe OS tuning, power plans, and driver-free hardware diagnostics in one portable executable. Data stays strictly in data\\ with near-0% idle footprint.',
    'hero.github': 'GitHub Source',
    'hero.meta_size': '9.43 MB Portable ZIP',
    'hero.meta_deps': 'Zero Runtime Deps',
    'hero.meta_lic': 'MIT / Apache-2.0',
    'demo.play': 'Play 60s 1080p Product Showcase',
    'ch.proc': 'Process Scheduling',
    'ch.mem': '8-Region Memory Clean',
    'ch.clean': 'Uninstaller & SysMgr',
    'ch.tweak': 'Tuning & Power Plans',
    'ch.hw': 'Hardware & Ctrl+K',
    'p1.t': 'Single EXE, Zero Deps',
    'p1.d': 'Statically linked native executable — no .NET, VC++ Redistributable, WebView2, or Python required.',
    'p2.t': 'Strict Local Data Isolation',
    'p2.d': 'All settings, rules, backups, and logs stay inside data\\ next to the exe — never in AppData or the Registry.',
    'p3.t': 'Auto Background Sleep',
    'p3.d': 'Pauses UI polling and trims working-set memory when minimized to tray or occluded by fullscreen games.',
    'p4.m': '0 Drivers',
    'p4.t': 'Driver-Free & Safe',
    'p4.d': '100% user-mode probes with zero kernel drivers, zero anti-cheat conflicts, and native RTSS OSD exclusion.',
    'feat.eyebrow': 'Unified Suite',
    'feat.title': 'Replace 8 Scattered System Utilities with One',
    'feat.sub': 'Organized into 4 clean workspaces with consistent controls, transactional rollback, and Ctrl+K command search.',
    'tab.perf': 'Performance',
    'tab.clean': 'Clean & Manage',
    'tab.tune': 'Tuning & Power',
    'tab.hw': 'Hardware & UX',
    'f.proc.tag': 'Live Scheduling',
    'f.proc.t': 'Process Manager',
    'f.proc.d': 'Monitor live CPU, RAM, and Disk I/O in grouped or flat views with DWM cloaked-window filtering. Tune CPU priority, P/E-core & SMT affinity, I/O, Memory, GPU priority, and Win11 EcoQoS.',
    'f.proc.l1': 'Per-core P/E-Core & Hyper-Threading selection',
    'f.proc.l2': 'Batch group context actions & working-set trim',
    'f.proc.l3': 'DWM filtering excludes hidden UWP shell hosts',
    'f.rules.tag': 'Automation',
    'f.rules.t': 'Rules Center',
    'f.rules.d': 'Configure persistent per-process rules: automatically boost priority, bind P-cores, and switch power plans on game launch, or throttle noisy background tasks.',
    'f.rules.l1': 'Affinity presets plus custom per-core bitmasks',
    'f.rules.l2': 'CPU limiter, instance cap, keep-awake & watchdog',
    'f.rules.l3': 'Auto-populates saved rules with 1-click update/remove',
    'f.mem.tag': 'Kernel APIs',
    'f.mem.t': 'Memory Cleaner',
    'f.mem.d': 'Uses native Windows NT memory APIs covering all 8 kernel regions with Gaming, Balanced, Deep, and Custom presets.',
    'f.mem.l1': 'Standby List, Priority-0 Standby, Page Combining & more',
    'f.mem.l2': 'Threshold-triggered & scheduled automatic cleanup',
    'f.mem.l3': 'Tray right-click Clean Memory follows checked regions',
    'f.uninst.tag': 'Deep Cleanup',
    'f.uninst.t': 'Uninstaller & Cleaner',
    'f.uninst.d': 'Runs each app’s native uninstaller first then scans leftover files and registry entries; cleans Windows & browser caches, 16 registry categories, hashes & file shredding.',
    'f.uninst.l1': 'Pre-scan ACL checks skip TrustedInstaller-locked keys',
    'f.uninst.l2': 'Browser caches unchecked by default to protect cookies',
    'f.uninst.l3': 'Optional pre-clean backups unified in Backup & Restore',
    'f.sysmgr.tag': '8 Managers',
    'f.sysmgr.t': 'System Manager',
    'f.sysmgr.d': 'Manage Startup items, Store Apps (4-step clean removal), Services & Drivers, Scheduled Tasks, Components, Context Menu, Windows Updates, and Browser Extensions.',
    'f.sysmgr.l1': 'Separates Win32 Services from Kernel/FS Drivers',
    'f.sysmgr.l2': '1-click Hide Microsoft Entries across managers',
    'f.sysmgr.l3': 'Full context menus jump to files, Registry & owner app',
    'f.wv2.tag': 'Signed Official',
    'f.wv2.t': 'WebView2 Lite',
    'f.wv2.d': 'Downloads official Microsoft installers with mandatory Authenticode verification, cleanly replaces existing installs with a trimmed runtime, and supports full Edge/WebView2 removal.',
    'f.wv2.l1': 'Cleanly removes existing version after download & verify',
    'f.wv2.l2': 'Live EdgeUpdate detection, telemetry & crashpad controls',
    'f.wv2.l3': 'Staging stays inside data\\cache, never touches C:\\Temp',
    'f.tweak.tag': 'Build-Gated',
    'f.tweak.t': 'System Tuning',
    'f.tweak.d': 'Categorized Explorer, Taskbar, Privacy, Network tweaks, 14 system/kernel switches (VBS, BBR2, DEP, Memory Compression, Hibernation, Reserved Storage), and Defender controls.',
    'f.tweak.l1': 'Reads live host registry/OS state without guessing',
    'f.tweak.l2': 'Automatic Win10 / Win11 build compatibility guard',
    'f.tweak.l3': 'Exports UTF-16 .reg snapshots & verifies every write',
    'f.power.tag': 'Hidden Settings',
    'f.power.t': 'Power Plans & Overlays',
    'f.power.d': 'Full tree of Windows power settings including hidden parameters and Power Mode Overlays, with simultaneous AC/DC editing and double-click jump to Registry.',
    'f.power.l1': 'Custom plans & background plan-lock watchdog',
    'f.power.l2': 'Shareable JSON / XML power profile export & import',
    'f.power.l3': 'Imports create an independent plan without overwriting defaults',
    'f.backup.tag': 'Selective Rollback',
    'f.backup.t': 'Backup & Restore',
    'f.backup.d': 'Chronological view of all System Tuning snapshots and cleaner backups, with filtering, original-value inspection, and per-item restore.',
    'f.backup.l1': 'Restores exact original value types or absence',
    'f.backup.l2': 'Auto-cleans records when manually reverted to original',
    'f.backup.l3': 'All snapshots live safely in local data\\ directory',
    'f.hw.tag': 'Driver-Free',
    'f.hw.t': 'Hardware Overview',
    'f.hw.d': 'One-box full PC spec sheet with 1-click copy plus 8 deep pages: CPU, Board, GPU, Monitor, RAM, Disk, Network, and Audio.',
    'f.hw.l1': 'Native CPUID instruction sets & live PDH core clocks',
    'f.hw.l2': 'CfgMgr32 PCIe link width & live NVML GPU telemetry',
    'f.hw.l3': 'Raw SMBIOS firmware tables & NVMe SMART health',
    'f.cmd.tag': 'Keyboard First',
    'f.cmd.t': 'Ctrl+K Command Search',
    'f.cmd.d': 'Press Ctrl+K anywhere to jump directly to any page, tweak, switch, hardware view, installed app, or live process.',
    'f.cmd.l1': 'Full keyboard navigation without digging through menus',
    'f.cmd.l2': 'Quick actions for memory clean, updates & download links',
    'f.cmd.l3': 'Instant Light/Dark themes and Chinese/English switching',
    'f.log.tag': 'Auditable',
    'f.log.t': 'Diagnostics & Feed Updates',
    'f.log.d': 'Logs previous + current sessions, OS build/EditionID, tuning actions, and panics into a 1-click export. Update checks use GitHub’s public Atom feed with zero API rate limits.',
    'f.log.l1': 'Update modal renders GitHub Markdown tables & checklists',
    'f.log.l2': 'Native .lnk startup shortcut preserves real app icon',
    'f.log.l3': 'Built-in uninstaller leaves zero files or startup ghosts',
    'os.eyebrow': 'Open Source · Zero Bloat',
    'os.title': 'Transparent, Reversible, and Respectful of Your PC',
    'os.sub': 'System tools touch processes, memory, and the registry — auditability matters. WinAtelier is fully open source on GitHub with automated architecture guardrails isolating all OS calls.',
    'os.repo': 'Browse Source on GitHub',
    'os.issues': 'Report an Issue',
    'c1.t': 'Zero Ads, Zero Bundling, Zero Telemetry',
    'c1.d': 'No hidden background traffic outside explicit update checks and official Microsoft WebView2 downloads.',
    'c2.t': 'Strict Layering & Guardrails',
    'c2.d': 'All low-level Win32 bindings live inside one dedicated crate verified by automated architecture tests.',
    'c3.t': 'One-Click Zero-Residue Uninstall',
    'c3.d': 'Automatically removes startup shortcuts, StartupApproved entries, and the entire portable folder.',
    'dlsec.title': 'Download WinAtelier',
    'dlsec.sub': 'Version V 0.2.0 Preview · Windows 10 22H2 / Windows 11 (x64) · 9.43 MB Portable ZIP',
    'dlsec.quark_desc': 'Official Quark Drive link. Unzip and run winatelier.exe directly with zero installation.',
    'dlsec.go_quark': 'Download via Quark Drive',
    'dlsec.copy_pwd': 'Code 1234 · Copy',
    'dlsec.baidu_desc': 'Official Baidu Netdisk mirror with access code 1234 pre-filled for reliable fast access.',
    'dlsec.go_baidu': 'Download via Baidu Netdisk ↗',
    'dlsec.oss_note': 'Fully open source under MIT / Apache-2.0. Inspect the code or contribute on GitHub:',
    'faq.title': 'Frequently Asked Questions',
    'faq.q1': 'Does WinAtelier require runtimes or write to the Registry?',
    'faq.a1': 'No. WinAtelier is a statically linked single portable executable with zero .NET, VC++, or WebView2 dependencies. All config, rules, backups, and logs stay strictly inside data\\ next to the exe.',
    'faq.q2': 'Will hardware monitoring or process tuning trigger anti-cheat?',
    'faq.a2': 'No. Every hardware and process probe runs purely in user mode without installing kernel drivers. It also exports RTSSHooksCompatibility so RivaTuner/Afterburner OSD never obscures the app.',
    'faq.q3': 'Does it support both Windows 10 and Windows 11?',
    'faq.a3': 'Yes — Windows 10 22H2 (x64) and all Windows 11 builds. System Tuning automatically checks your OS build to disable inapplicable Win10/Win11-only items and snapshots original values before every change.',
    'faq.q4': 'How do I uninstall WinAtelier completely?',
    'faq.a4': 'Open Settings → Data & About and click Uninstall WinAtelier twice. It cleans startup shortcuts, StartupApproved entries, and deletes the portable folder and data directory automatically.',
    'footer.brand': 'WinAtelier',
  };

  const ZH = {};
  document.querySelectorAll('[data-i18n]').forEach((el) => {
    ZH[el.getAttribute('data-i18n')] = el.innerHTML;
  });

  const langBtn = document.getElementById('lang-toggle');
  const langLabel = document.getElementById('lang-label');

  // ---------------- Dynamic Latest Version Metadata ----------------
  let versionMeta = {
    versionShort: (document.querySelector('[data-wa-ver-short]')?.textContent || 'V 0.2.0').trim(),
    versionFull: (document.querySelector('[data-wa-ver-full]')?.textContent || 'V 0.2.0 Preview').trim(),
    versionZh: 'V 0.2.0 预览版',
    sizeMB: '9.43',
    sha256: (document.getElementById('sha-copy-btn')?.getAttribute('data-copy') || '').trim(),
  };

  function renderVersionMeta() {
    const isEn = currentLang === 'en';
    const verShort = versionMeta.versionShort || 'V 0.2.0';
    const verFull = versionMeta.versionFull || verShort;
    const verZh = versionMeta.versionZh || verFull;
    const sizeMB = (versionMeta.sizeMB || '').toString().trim();
    const sha = (versionMeta.sha256 || '').toString().trim().toUpperCase();

    document.querySelectorAll('[data-wa-ver-short]').forEach((el) => {
      el.textContent = verShort;
    });
    document.querySelectorAll('[data-wa-ver-full]').forEach((el) => {
      el.textContent = verFull;
    });

    const popTitle = document.getElementById('dl-pop-title');
    if (popTitle) {
      popTitle.textContent = isEn
        ? `Choose a Cloud Mirror (${verFull})`
        : `选择网盘下载（${verZh}）`;
    }

    const quarkSub = document.getElementById('dl-quark-sub');
    if (quarkSub) {
      quarkSub.textContent = sizeMB
        ? (isEn ? `Fast direct mirror · ${sizeMB} MB` : `国内高速直连 · ${sizeMB} MB`)
        : (isEn ? 'Fast direct mirror' : '国内高速直连');
    }

    const heroSize = document.getElementById('hero-meta-size');
    if (heroSize) {
      heroSize.textContent = sizeMB
        ? (isEn ? `${sizeMB} MB Portable ZIP` : `${sizeMB} MB 便携包`)
        : (isEn ? 'Portable ZIP' : '绿色便携包');
    }

    const dlSecSub = document.getElementById('dlsec-sub');
    if (dlSecSub) {
      const sizePart = sizeMB
        ? (isEn ? ` · ${sizeMB} MB Portable ZIP` : ` · ${sizeMB} MB 绿色便携包`)
        : '';
      dlSecSub.textContent = isEn
        ? `Version ${verFull} · Windows 10 22H2 / Windows 11 (x64)${sizePart}`
        : `当前版本 ${verFull} · 适用 Windows 10 22H2 / Windows 11 (x64)${sizePart}`;
    }

    const shaBtn = document.getElementById('sha-copy-btn');
    const shaCode = document.getElementById('sha-short-code');
    if (shaBtn && shaCode) {
      if (sha.length >= 16) {
        shaBtn.hidden = false;
        shaBtn.setAttribute('data-copy', sha);
        shaCode.textContent = `${sha.slice(0, 8)}…${sha.slice(-8)}`;
      } else {
        shaBtn.hidden = true;
      }
    }
  }

  function applyLang(lang) {
    currentLang = lang;
    root.lang = lang === 'en' ? 'en' : 'zh-CN';
    const dict = lang === 'en' ? EN : ZH;
    document.querySelectorAll('[data-i18n]').forEach((el) => {
      const k = el.getAttribute('data-i18n');
      if (dict[k] !== undefined) el.innerHTML = dict[k];
    });
    renderVersionMeta();
    if (langLabel) langLabel.textContent = lang === 'en' ? '中文' : 'EN';
    document.title = lang === 'en'
      ? 'WinAtelier — All-in-One Open-Source Windows Performance & System Suite'
      : 'WinAtelier · Windows 工坊 — 专为 Windows 性能优化打造的一站式开源工具箱';
    const active = tabs.find((t) => t.classList.contains('is-active'));
    requestAnimationFrame(() => moveIndicator(active));
  }

  if (langBtn) {
    langBtn.addEventListener('click', () => {
      const next = currentLang === 'zh' ? 'en' : 'zh';
      localStorage.setItem('wa-lang', next);
      applyLang(next);
    });
  }

  applyLang(currentLang);
  fetch('./data/version.json', { cache: 'no-cache' })
    .then((r) => (r.ok ? r.json() : null))
    .then((data) => {
      if (!data || !data.versionShort) return;
      versionMeta = { ...versionMeta, ...data };
      renderVersionMeta();
    })
    .catch(() => {});

  window.addEventListener('load', () => {
    const active = tabs.find((t) => t.classList.contains('is-active'));
    moveIndicator(active);
  });
})();
