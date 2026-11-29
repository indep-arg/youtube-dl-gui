import { DialogFilter, open } from '@tauri-apps/plugin-dialog';

export function useDialog() {
  const openPathDialog = (multiple: boolean, directory: boolean, filters?: DialogFilter[]) => {
    return open({ multiple, directory, filters });
  };

  return {
    openPathDialog,
  };
}
