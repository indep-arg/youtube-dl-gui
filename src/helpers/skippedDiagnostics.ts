import type { useI18n } from 'vue-i18n';

export const INPUT_FILTER_SKIPPED_CODE = 'input_filter_skipped';

type GroupedSkippedDiagnostic = {
  message: string;
  count: number;
  diagnostics: MediaDiagnostic[];
};

export function isSkippedDiagnostic(diagnostic: MediaDiagnostic): boolean {
  return diagnostic.level === 'warning' && diagnostic.code === INPUT_FILTER_SKIPPED_CODE;
}

export function countSkippedDiagnostics(diagnostics: MediaDiagnostic[]): number {
  return diagnostics.filter(isSkippedDiagnostic).length;
}

export function groupSkippedDiagnostics(diagnostics: MediaDiagnostic[]): GroupedSkippedDiagnostic[] {
  const grouped = new Map<string, GroupedSkippedDiagnostic>();

  for (const diagnostic of diagnostics) {
    if (!isSkippedDiagnostic(diagnostic)) continue;

    const existing = grouped.get(diagnostic.message);
    if (existing) {
      existing.count += 1;
      existing.diagnostics.push(diagnostic);
      continue;
    }

    grouped.set(diagnostic.message, {
      message: diagnostic.message,
      count: 1,
      diagnostics: [diagnostic],
    });
  }

  return [...grouped.values()].sort((a, b) => b.count - a.count || a.message.localeCompare(b.message));
}

/** The text for the failed and skipped items of a playlist, or an empty string when there are none. */
export function describeItemOutcome(
  t: ReturnType<typeof useI18n>['t'],
  failed: number,
  skipped: number,
): string {
  if (failed > 0 && skipped > 0) {
    return t('media.steps.configure.metadata.failedAndSkippedCount', { failed, skipped });
  }
  if (failed > 0) {
    return t('media.steps.configure.metadata.failedCount', { amount: failed });
  }
  if (skipped > 0) {
    return t('media.steps.configure.metadata.skippedCount', { amount: skipped });
  }
  return '';
}
