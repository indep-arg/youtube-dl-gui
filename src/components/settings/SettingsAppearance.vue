<template>
  <base-fieldset
      :legend="t('settings.appearance.legend')"
      :label="t('settings.appearance.legendLabel')"
  >
    <label class="font-semibold" for="theme">
      {{ t('settings.appearance.theme.label') }}
    </label>
    <select
        id="theme"
        v-model="settings.appearance.theme"
        class="select mb-2"
    >
      <option value="system">
        {{
          t('settings.appearance.theme.options.system', {
            theme: systemTheme === 'dark'
                ? t('settings.appearance.theme.options.dark')
                : t('settings.appearance.theme.options.light')
          })
        }}
      </option>
      <option value="light">{{ t('settings.appearance.theme.options.light') }}</option>
      <option value="dark">{{ t('settings.appearance.theme.options.dark') }}</option>
    </select>
    <label class="font-semibold mb-2" for="language">
      {{ t('settings.appearance.language.label') }}
    </label>
    <select
        id="language"
        v-model="settings.appearance.language"
        class="select mb-2"
    >
      <option value="system">{{ t('settings.appearance.language.options.system', { language: systemLocale }) }}</option>
      <option v-for="option in languageOptions()" :key="option.value" :value="option.value">{{ option.label }}</option>
    </select>
    <label class="font-semibold" for="expandedOptions">
      {{ t('settings.appearance.expandedOptions.label') }}
    </label>
    <select
        id="expandedOptions"
        v-model="settings.appearance.expandedOptions"
        class="select"
    >
      <option value="none">{{ t('settings.appearance.expandedOptions.options.none') }}</option>
      <option value="encodings">{{ t('settings.appearance.expandedOptions.options.encodings') }}</option>
      <option value="tracks">{{ t('settings.appearance.expandedOptions.options.tracks') }}</option>
    </select>
    <p class="label">{{ t('settings.appearance.expandedOptions.hint') }}</p>
  </base-fieldset>
</template>

<script setup lang="ts">
import BaseFieldset from '../base/BaseFieldset.vue';
import { Settings } from '../../tauri/types/config.ts';
import { useI18n } from 'vue-i18n';
import { computed } from 'vue';
import { SelectOption } from '../../helpers/forms.ts';
import { useTheme } from '../../composables/useTheme.ts';
import { availableLocales, getDefaultLocale } from '../../i18n.ts';
import { languageOptionsLookup, SubtitleLanguageOption } from '../../helpers/subtitles/languages.ts';

const { t } = useI18n();
const settings = defineModel<Settings>({ required: true });

const { systemTheme } = useTheme();

function languageLabel(language: SubtitleLanguageOption): string {
  return language.nativeName && language.nativeName !== language.englishName
    ? `${language.englishName} - ${language.nativeName}`
    : language.englishName;
}

const languageOptions = (): SelectOption[] => Object.keys(availableLocales)
  .map(locale => languageOptionsLookup.get(locale))
  .filter((language): language is SubtitleLanguageOption => language !== undefined)
  .map(language => ({ label: languageLabel(language), value: language.code }))
  .sort((a, b) => a.label.localeCompare(b.label));

const systemLocale = computed(() => {
  const defaultLocale = getDefaultLocale();
  const language = languageOptionsLookup.get(defaultLocale);
  return language ? language.nativeName : defaultLocale;
});
</script>
