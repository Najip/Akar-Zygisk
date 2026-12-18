/* Akar Zygisk WebUI translations: English (default), Chinese, Indonesian. */
(function (root) {
  'use strict';
  const LANG_KEY = 'akar_lang';
  const SUPPORTED = ['en', 'zh', 'id'];
  const I18N = {
    en: {
      'app.title': 'Akar Zygisk',
      'app.sub': 'Standalone Zygisk for KernelSU and Magisk',
      'app.loading': 'Loading…',
      'tab.status': 'Status',
      'tab.modules': 'Modules',
      'tab.settings': 'Settings',

      'hero.working': 'Working',
      'hero.problem': 'Not working',
      'hero.partial': 'Starting up',
      'hero.checking': 'Checking…',
      'hero.subWorking': 'Zygote is injected and the daemon is running.',
      'hero.subChecking': 'Reading the daemon state…',
      'hero.subNoBridge': 'Open this from your root manager to see live status.',
      'hero.subReason': 'Reason: {reason}',
      'hero.subStopped': 'Injection is stopped. Modules will not load until it recovers.',

      'status.env': 'Environment',
      'status.root': 'Root',
      'status.version': 'Version',
      'status.monitor': 'Monitor',
      'status.abi': 'ABI {abi}',
      'status.zygote': 'Zygote',
      'status.daemon': 'Daemon',
      'status.injected': 'injected',
      'status.notInjected': 'not injected',
      'status.unknown': 'unknown',
      'status.running': 'running',
      'status.crashed': 'crashed',
      'status.tracing': 'tracing',
      'status.stopped': 'stopped',
      'status.device': 'Device',
      'status.android': 'Android',
      'status.mode': 'Mode',
      'status.mode.builtin': 'KernelSU (built-in)',
      'status.mode.lkm': 'KernelSU (LKM)',
      'status.susfs': 'SUSFS',
      'status.detected': 'detected',
      'status.rootUnusable': 'Root is not usable — modules still load, but grant and denylist checks are off.',

      'mod.zygiskTitle': 'Zygisk modules',
      'mod.znTitle': 'Zygisk Next API modules',
      'mod.none': 'No Zygisk modules loaded.',
      'mod.znNone': 'No Zygisk Next API modules found.',
      'mod.znNote': 'Detected from zn_modules.txt. Loading ZN API modules needs the ZN runtime, which is not in this build yet.',
      'mod.companion': 'companion',
      'mod.targets': 'Targets: {t}',
      'mod.count': '{n} module',
      'mod.countPlural': '{n} modules',

      'set.memTitle': 'Mirage',
      'set.memDesc': 'Mirage moves module code out of its file-backed memory into anonymous memory after an app is specialized, so it leaves no backing file. Experimental — turn off if an app misbehaves. Applies to apps started after the change.',
      'set.umountTitle': 'Module unmount',
      'set.umountDesc': 'Let Akar hide module and root mounts from apps on the denylist, using its own unmount. Off by default.',
      'set.umountOwned': 'Handled by {owner} — Akar leaves unmounting to it to avoid conflicts.',
      'owner.susfs': 'SUSFS',
      'owner.ksu': 'KernelSU kernel umount',
      'upd.title': 'Updates',
      'upd.desc': 'Checks the GitHub releases of Akar Zygisk. Flash a new version from your root manager.',
      'upd.installed': 'Installed',
      'upd.latest': 'Latest',
      'upd.none': 'none',
      'upd.check': 'Check for update',
      'upd.open': 'Open {tag}',
      'upd.failed': 'Update check failed',
      'set.logTitle': 'Save log to Download',
      'set.logDesc': 'Collect the daemon log and recent logcat into a text file in Download. Account names and e-mail addresses are removed.',
      'set.logBtn': 'Save log',
      'set.logSaved': 'Saved to {f}',
      'set.logFail': 'Could not save the log',
      'set.collecting': 'Collecting…',
      'set.langCard': 'Language',
      'set.themeCard': 'Theme',
      'set.linksCard': 'Links',
      'set.linksDesc': 'Source, releases and the author.',

      'lang.system': 'System', 'lang.en': 'English', 'lang.zh': '中文', 'lang.id': 'Indonesia',
      'theme.system': 'System', 'theme.light': 'Light', 'theme.dark': 'Dark', 'theme.amoled': 'AMOLED',
      'link.repo': 'Repository', 'link.releases': 'Releases', 'link.profile': 'GitHub profile',

      'toast.themeUpdated': 'Theme updated',
      'toast.langUpdated': 'Language updated',
      'toast.saveFailed': 'Could not save ({err})',
      'err.noBridge': 'No root manager bridge'
    },
    zh: {
      'app.title': 'Akar Zygisk',
      'app.sub': '适用于 KernelSU 与 Magisk 的独立 Zygisk',
      'app.loading': '加载中…',
      'tab.status': '状态', 'tab.modules': '模块', 'tab.settings': '设置',
      'hero.working': '运行正常', 'hero.problem': '未在运行', 'hero.partial': '正在启动', 'hero.checking': '检查中…',
      'hero.subWorking': 'Zygote 已注入,守护进程运行中。',
      'hero.subChecking': '正在读取守护进程状态…',
      'hero.subNoBridge': '请从 Root 管理器中打开以查看实时状态。',
      'hero.subReason': '原因:{reason}',
      'hero.subStopped': '注入已停止,恢复前模块不会加载。',
      'status.env': '环境', 'status.root': 'Root', 'status.version': '版本', 'status.monitor': '监视器',
      'status.abi': 'ABI {abi}', 'status.zygote': 'Zygote', 'status.daemon': '守护进程',
      'status.injected': '已注入', 'status.notInjected': '未注入', 'status.unknown': '未知',
      'status.running': '运行中', 'status.crashed': '已崩溃', 'status.tracing': '追踪中', 'status.stopped': '已停止',
      'status.device': '设备', 'status.android': 'Android',
      'status.mode': '模式', 'status.mode.builtin': 'KernelSU(内置)', 'status.mode.lkm': 'KernelSU(LKM)', 'status.susfs': 'SUSFS', 'status.detected': '已检测',
      'status.rootUnusable': 'Root 不可用——模块仍会加载,但授权与排除列表检查已关闭。',
      'mod.zygiskTitle': 'Zygisk 模块', 'mod.znTitle': 'Zygisk Next API 模块',
      'mod.none': '未加载任何 Zygisk 模块。', 'mod.znNone': '未发现 Zygisk Next API 模块。',
      'mod.znNote': '从 zn_modules.txt 检测。加载 ZN API 模块需要 ZN 运行时,此构建尚未包含。',
      'mod.companion': '伴生进程', 'mod.targets': '目标:{t}',
      'mod.count': '{n} 个模块', 'mod.countPlural': '{n} 个模块',
      'set.memTitle': 'Mirage(匿名内存)',
      'set.memDesc': '应用特化后,将模块代码从文件映射内存移至匿名内存。实验性——如应用异常请关闭。对更改后启动的应用生效。',
      'set.umountTitle': '模块卸载', 'set.umountDesc': '让 Akar 用自己的卸载,对排除列表中的应用隐藏模块与 Root 挂载。默认关闭。',
      'set.umountOwned': '由 {owner} 处理——Akar 不再卸载以避免冲突。',
      'owner.susfs': 'SUSFS', 'owner.ksu': 'KernelSU 内核卸载',
      'upd.title': '更新', 'upd.desc': '检查 Akar Zygisk 的 GitHub 发行版。请从 Root 管理器刷入新版本。',
      'upd.installed': '已安装', 'upd.latest': '最新', 'upd.none': '无', 'upd.check': '检查更新', 'upd.open': '打开 {tag}', 'upd.failed': '检查更新失败',
      'set.logTitle': '保存日志到下载', 'set.logDesc': '将守护进程日志与近期 logcat 收集为下载目录中的文本文件。账号名与邮箱已移除。',
      'set.logBtn': '保存日志', 'set.logSaved': '已保存到 {f}', 'set.logFail': '无法保存日志', 'set.collecting': '收集中…',
      'set.langCard': '语言', 'set.themeCard': '主题', 'set.linksCard': '链接', 'set.linksDesc': '源码、发行版与作者。',
      'lang.system': '系统', 'lang.en': 'English', 'lang.zh': '中文', 'lang.id': 'Indonesia',
      'theme.system': '系统', 'theme.light': '浅色', 'theme.dark': '深色', 'theme.amoled': 'AMOLED',
      'link.repo': '仓库', 'link.releases': '发行版', 'link.profile': 'GitHub 主页',
      'toast.themeUpdated': '主题已更新', 'toast.langUpdated': '语言已更新', 'toast.saveFailed': '无法保存({err})',
      'err.noBridge': '无 Root 管理器桥接'
    },
    id: {
      'app.title': 'Akar Zygisk',
      'app.sub': 'Zygisk mandiri untuk KernelSU dan Magisk',
      'app.loading': 'Memuat…',
      'tab.status': 'Status', 'tab.modules': 'Modul', 'tab.settings': 'Pengaturan',
      'hero.working': 'Berjalan', 'hero.problem': 'Tidak berjalan', 'hero.partial': 'Memulai', 'hero.checking': 'Memeriksa…',
      'hero.subWorking': 'Zygote tersuntik dan daemon berjalan.',
      'hero.subChecking': 'Membaca status daemon…',
      'hero.subNoBridge': 'Buka dari manajer root untuk melihat status langsung.',
      'hero.subReason': 'Alasan: {reason}',
      'hero.subStopped': 'Penyuntikan berhenti. Modul tidak dimuat sampai pulih.',
      'status.env': 'Lingkungan', 'status.root': 'Root', 'status.version': 'Versi', 'status.monitor': 'Monitor',
      'status.abi': 'ABI {abi}', 'status.zygote': 'Zygote', 'status.daemon': 'Daemon',
      'status.injected': 'tersuntik', 'status.notInjected': 'tidak tersuntik', 'status.unknown': 'tidak diketahui',
      'status.running': 'berjalan', 'status.crashed': 'mogok', 'status.tracing': 'melacak', 'status.stopped': 'berhenti',
      'status.device': 'Perangkat', 'status.android': 'Android',
      'status.mode': 'Mode', 'status.mode.builtin': 'KernelSU (bawaan)', 'status.mode.lkm': 'KernelSU (LKM)', 'status.susfs': 'SUSFS', 'status.detected': 'terdeteksi',
      'status.rootUnusable': 'Root tidak dapat dipakai — modul tetap dimuat, tetapi cek izin dan denylist mati.',
      'mod.zygiskTitle': 'Modul Zygisk', 'mod.znTitle': 'Modul Zygisk Next API',
      'mod.none': 'Tidak ada modul Zygisk yang dimuat.', 'mod.znNone': 'Tidak ada modul Zygisk Next API.',
      'mod.znNote': 'Terdeteksi dari zn_modules.txt. Memuat modul ZN API butuh runtime ZN, belum ada di build ini.',
      'mod.companion': 'pendamping', 'mod.targets': 'Target: {t}',
      'mod.count': '{n} modul', 'mod.countPlural': '{n} modul',
      'set.memTitle': 'Mirage (memori anonim)',
      'set.memDesc': 'Setelah aplikasi dispesialisasi, pindahkan kode modul dari memori berbasis berkas ke memori anonim. Eksperimental — matikan bila aplikasi bermasalah. Berlaku untuk aplikasi yang dimulai setelah perubahan.',
      'set.umountTitle': 'Unmount modul', 'set.umountDesc': 'Biarkan Akar menyembunyikan mount modul dan root dari aplikasi di denylist, dengan unmount-nya sendiri. Mati secara bawaan.',
      'set.umountOwned': 'Ditangani oleh {owner} — Akar tidak ikut unmount agar tidak bentrok.',
      'owner.susfs': 'SUSFS', 'owner.ksu': 'KernelSU kernel umount',
      'upd.title': 'Pembaruan', 'upd.desc': 'Memeriksa rilis GitHub Akar Zygisk. Pasang versi baru dari manajer root Anda.',
      'upd.installed': 'Terpasang', 'upd.latest': 'Terbaru', 'upd.none': 'tidak ada', 'upd.check': 'Periksa pembaruan', 'upd.open': 'Buka {tag}', 'upd.failed': 'Pemeriksaan pembaruan gagal',
      'set.logTitle': 'Simpan log ke Download', 'set.logDesc': 'Kumpulkan log daemon dan logcat terbaru ke berkas teks di Download. Nama akun dan alamat email dihapus.',
      'set.logBtn': 'Simpan log', 'set.logSaved': 'Tersimpan di {f}', 'set.logFail': 'Gagal menyimpan log', 'set.collecting': 'Mengumpulkan…',
      'set.langCard': 'Bahasa', 'set.themeCard': 'Tema', 'set.linksCard': 'Tautan', 'set.linksDesc': 'Sumber, rilis, dan penulis.',
      'lang.system': 'Sistem', 'lang.en': 'English', 'lang.zh': '中文', 'lang.id': 'Indonesia',
      'theme.system': 'Sistem', 'theme.light': 'Terang', 'theme.dark': 'Gelap', 'theme.amoled': 'AMOLED',
      'link.repo': 'Repositori', 'link.releases': 'Rilis', 'link.profile': 'Profil GitHub',
      'toast.themeUpdated': 'Tema diperbarui', 'toast.langUpdated': 'Bahasa diperbarui', 'toast.saveFailed': 'Gagal menyimpan ({err})',
      'err.noBridge': 'Tidak ada jembatan manajer root'
    }
  };

  let mode = 'system';
  const resolve = () => {
    if (mode !== 'system') return SUPPORTED.includes(mode) ? mode : 'en';
    const sys = (navigator.language || 'en').toLowerCase();
    if (sys.startsWith('zh')) return 'zh';
    if (sys.startsWith('id') || sys.startsWith('in')) return 'id';
    return 'en';
  };
  const I = {
    init() { try { mode = localStorage.getItem(LANG_KEY) || 'system'; } catch (e) { mode = 'system'; } },
    getMode() { return mode; },
    setMode(m) { mode = SUPPORTED.includes(m) ? m : 'system'; try { localStorage.setItem(LANG_KEY, mode); } catch (e) { /* ignore */ } },
    t(key, vars) {
      const lang = resolve();
      let s = (I18N[lang] && I18N[lang][key]) || I18N.en[key] || key;
      if (vars) for (const k in vars) s = s.replace(new RegExp('\\{' + k + '\\}', 'g'), vars[k]);
      return s;
    }
  };
  root.I18n = I;
})(typeof window !== 'undefined' ? window : this);
