import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import {
  checkAbout,
  checkBackups,
  checkCatalog,
  checkFound,
  checkCleaned,
  checkDeviceList,
  checkExplained,
  checkHistory,
  checkJunk,
  checkMemory,
  checkModels,
  checkNumber,
  checkOutside,
  checkReading,
  checkRemovePreview,
  checkReportInfo,
  checkRun,
  checkStartData,
  checkTraits,
  checkUpdates,
  checkLeftovers,
  checkStayed,
  type Bridge,
  type Listeners,
} from './types.ts';

export function createReal(): Bridge {
  const own = getCurrentWindow();
  return {
    start: async () => checkStartData(await invoke('start')),
    refresh: () => invoke('refresh'),
    mark: (name) => void invoke('mark', { name }),
    set: (key, value) => invoke('set_setting', { key, value }),
    listen: async (listeners) => {
      const on = <K extends keyof Listeners>(event: K) =>
        listen<Parameters<Listeners[K]>[0]>(event, ({ payload }) => (listeners[event] as (data: unknown) => void)(payload));
      const checked = <K extends keyof Listeners>(event: K, check: (value: unknown) => Parameters<Listeners[K]>[0]) =>
        listen(event, ({ payload }) => (listeners[event] as (data: unknown) => void)(check(payload)));
      await Promise.all([on('change'), on('icons'), on('unreadable'), checked('run', checkRun), checked('outside', checkOutside), on('closing'), checked('reading', checkReading), checked('traits', checkTraits), checked('memory', checkMemory)]);
    },
    previewRemove: async (ids) => checkRemovePreview(await invoke('preview_remove', { ids })),
    startRemove: (ids) => invoke('start_remove', { ids }),
    answer: (answer) => (answer === 'finish' ? invoke('finish_run') : answer === 'showQuestion' ? invoke('show_question') : invoke('answer', { answer })),
    leave: () => invoke('leave'),
    stay: () => invoke('stay'),
    run: async () => checkRun(await invoke('current_run')),
    closeProgram: (id) => invoke('close_program', { id }),
    openFolder: (id) => invoke('open_folder', { id }),
    watchMemory: (on) => invoke('watch_memory', { on }),
    updates: async () => checkUpdates(await invoke('updates')),
    startUpdate: (ids, shown = false) => invoke('start_update', { ids, shown }),
    catalogAtOnce: async () => checkCatalog(await invoke('catalog_at_once')),
    catalogSize: () => invoke<number>('catalog_size'),
    catalog: async () => checkCatalog(await invoke('catalog')),
    searchCatalog: async (query) => checkFound(await invoke('search_catalog', { query })),
    browseCatalog: async (start) => checkFound(await invoke('browse_catalog', { start })),
    catalogDetails: async (ids) => checkCatalog(await invoke('catalog_details', { ids })),
    startInstall: (ids, shown = false) => invoke('start_install', { ids, shown }),
    about: async (id) => checkAbout(await invoke('about', { id })),
    openHomepage: (id) => invoke('open_homepage', { id }),
    junk: async () => checkJunk(await invoke('junk')),
    clean: async (ids) => checkCleaned(await invoke('clean', { ids })),
    restoreSettings: (backup, program) => invoke('restore_settings', { backup, program }),
    deleteBackup: (id) => invoke('delete_backup', { id }),
    leftovers: async (backup) => checkLeftovers(await invoke('leftovers', { backup })),
    explainLeftovers: async (backup, marks) => checkExplained(await invoke('explain_leftovers', { backup, marks })),
    clearLeftovers: async (backup, marks) => checkStayed(await invoke('clear_leftovers', { backup, marks })),
    restoreLeftovers: async (backup, program) => checkStayed(await invoke('restore_leftovers', { backup, program })),
    openRestore: () => invoke('open_restore'),
    devices: async () => checkDeviceList(await invoke('devices')),
    checkDevices: async (again) => checkDeviceList(await invoke('check_devices', { again })),
    openDevice: (opens) => invoke('open_device', { opens }),
    history: async () => checkHistory(await invoke('history')),
    backups: async () => checkBackups(await invoke('list_backups')),
    reportInfo: async () => checkReportInfo(await invoke('report_info')),
    crashed: () => invoke('crashed'),
    openReport: (title, text, rest) => invoke('open_report', { title, text, rest }),
    sendReport: async (title, text, rest, contact, picture) => checkNumber(await invoke('send_report', { title, text, rest, contact, picture })),
    capture: async () => new Blob([await invoke<ArrayBuffer>('capture')], { type: 'image/png' }),
    copyPicture: (picture) => navigator.clipboard.write([new ClipboardItem({ 'image/png': picture })]),
    copyText: (text) => navigator.clipboard.writeText(text),
    showPicture: async (picture) => invoke('show_picture', new Uint8Array(await picture.arrayBuffer())),
    aiModels: async () => checkModels(await invoke('ai_models')),
    aiHasKey: (service) => invoke('ai_has_key', { service }),
    aiSaveKey: (service, key) => invoke('ai_save_key', { service, key }),
    aiDeleteKey: (service) => invoke('ai_delete_key', { service }),
    icon: (id, revision) => `http://icon.localhost/${encodeURIComponent(id)}?v=${revision}`,
    window: {
      minimize: () => void own.minimize(),
      maximize: () => void own.toggleMaximize(),
      close: () => void own.close(),
      onMaximized: (tell) => {
        const ask = async () => tell(await own.isMaximized());
        void ask();
        void own.onResized(ask);
      },
    },
  };
}
