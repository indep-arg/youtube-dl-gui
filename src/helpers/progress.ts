import { MediaGroupProgressPayload } from '../tauri/types/progress';

export function computeGroupPercentage(p?: MediaGroupProgressPayload): number {
  if (!p?.done || !p.total) return 0;
  return (p.done / p.total) * 100;
}

export function capitalizeFirstLetter(value?: string): string {
  return (value ?? '').charAt(0).toUpperCase() + String(value).slice(1);
}
