<script lang="ts">
 import { IconAlertTriangle, IconArrowUpRight, IconChevronRight, IconRefresh } from '@tabler/icons-svelte';
 import { t, type TranslationKey } from './i18n.svelte';
 import type { ConflictFinding, ConflictMod, ConflictReport } from './types';

 let { report, loading, error, disabled, onscan, oninspect, canInspect }:{
  report: ConflictReport | null;
  loading: boolean;
  error: string;
  disabled: boolean;
  onscan: () => void;
  oninspect: (mod: ConflictMod) => void;
  canInspect: (id: string) => boolean;
 } = $props();

 const kinds: Record<ConflictFinding['kind'], TranslationKey> = {
  project: 'conflictProject', patch: 'conflictPatch', asset: 'conflictAsset',
 };
 let query = $state('');
 let strongOnly = $state(false);
 let showDetails = $state(false);
 let expanded = $state<Record<string, boolean>>({});
 const filtered = $derived((report?.findings ?? []).filter(finding => {
  if (strongOnly && finding.level !== 'conflict') return false;
  const term = query.trim().toLowerCase();
  return !term || [finding.target, ...finding.mods.flatMap(mod => [mod.name, mod.file, mod.path, mod.detail])]
   .some(value => value.toLowerCase().includes(term));
 }));
 const groups = $derived.by(() => {
  const result = new Map<string, ConflictFinding[]>();
  for (const [index, finding] of filtered.entries()) {
   const key = finding.kind === 'asset'
    ? JSON.stringify([finding.level, ...finding.mods.map(mod => mod.mod_id)])
    : String(index);
   const group = result.get(key);
   if (group) group.push(finding);
   else result.set(key, [finding]);
  }
  return [...result];
 });
 const scanLabel = $derived(t(report || error ? 'conflictRescan' : 'checkModConflicts'));
 const hasWarnings = $derived(!!(report?.findings.length || report?.warnings.length || report?.omitted_warnings || report?.legacy_without_enabler || error));
</script>

<section class="conflict-section" aria-label={t('modConflicts')}>
 <div class="conflict-header">
  <button class="conflict-toggle" aria-expanded={showDetails} aria-controls={showDetails ? 'mod-conflicts-results' : undefined} onclick={() => showDetails = !showDetails}>
   <IconChevronRight size={13} class={showDetails ? 'conflicts-expanded' : ''}/>
   <IconAlertTriangle size={15} class={hasWarnings ? 'conflicts-present' : ''}/>
   <span>{t('modConflicts')}</span>
  </button>
  {#if loading}<p role="status">{t('conflictScanning')}</p>
  {:else if report}
   <p role="status">{t('conflictSummary',{mods:report.mods_scanned, findings:report.findings.length + report.omitted})}</p>
  {/if}
  <button class="icon conflict-scan" disabled={loading || disabled} title={scanLabel} aria-label={scanLabel} onclick={onscan}>
   <IconRefresh size={15} class={loading ? 'spin' : ''}/>
  </button>
 </div>
 {#if error}<p class="conflict-error form-error" role="alert">{error}</p>{/if}
 {#if showDetails}
 <div id="mod-conflicts-results" class="conflict-content" aria-busy={loading}>
  <p class="conflict-scope">{t('conflictScope')}</p>
  {#if report}
  {#if report.findings.length}
   <div class="conflict-toolbar">
    <input type="search" placeholder={t('conflictSearch')} aria-label={t('conflictSearch')} bind:value={query}/>
    <label><input type="checkbox" bind:checked={strongOnly}/>{t('conflictStrongOnly')}</label>
   </div>
  {/if}
  {#if report.legacy_without_enabler}
   <p class="conflict-notice">{t('conflictSkippedLegacy',{count:report.legacy_without_enabler})}</p>
  {/if}
  {#if report.warnings.length || report.omitted_warnings}
   <details class="conflict-notice">
    <summary>{t('conflictWarnings',{count:report.warnings.length + report.omitted_warnings})}</summary>
    <ul>{#each report.warnings as warning}<li>{warning}</li>{/each}</ul>
    {#if report.omitted_warnings}<p>{t('conflictOmitted',{count:report.omitted_warnings})}</p>{/if}
   </details>
  {/if}
  {#each groups as [key, group] (key)}
   {#if group.length === 1}
    {@render findingCard(group[0])}
   {:else}
    <details class="conflict-assets" open={expanded[key] ?? false} ontoggle={event => expanded[key] = event.currentTarget.open}>
     <summary>
      <span class="conflict-group-label">{@render labels(group[0])}<span>{group.length}</span></span>
      <strong>{group[0].mods.map(mod => mod.name).join(' ↔ ')}</strong>
     </summary>
     {#if expanded[key]}
      {#each group as finding}
       {@render findingCard(finding, false)}
      {/each}
     {/if}
    </details>
   {/if}
  {:else}
   <p class="conflict-empty">{t(report.findings.length ? 'conflictNoMatches' : report.mods_scanned ? 'conflictEmpty' : 'conflictNoMods')}</p>
  {/each}
  {#if report.omitted}<p class="conflict-notice">{t('conflictOmitted',{count:report.omitted})}</p>{/if}
  {#if report.shared_dependencies?.length}
   <details class="conflict-shared">
    <summary>{t('conflictSharedDependencies',{count:report.shared_dependencies.length})}</summary>
    <p>{t('conflictSharedDependenciesHint')}</p>
    <ul>{#each report.shared_dependencies as dependency}<li><code>{dependency.target}</code><small>{t('conflictSharedDependencyMods',{count:dependency.mods})}</small></li>{/each}</ul>
   </details>
  {/if}
  {/if}
 </div>
 {/if}
</section>

{#snippet labels(finding: ConflictFinding)}
 <span class="conflict-labels">
  <span class:strong={finding.level === 'conflict'}>{t(finding.level === 'conflict' ? 'conflictStrong' : 'conflictOverlap')}</span>
  <span>{t(kinds[finding.kind])}</span>
 </span>
{/snippet}

{#snippet findingCard(finding: ConflictFinding, showLabels = true)}
 <article class="conflict-finding">
  {#if showLabels}{@render labels(finding)}{/if}
  <h3>{finding.target}</h3>
  <ul>
   {#each finding.mods as mod}
    <li>
     <div class="conflict-member">
      <strong>{mod.name}</strong>
      <span title={mod.path}>{mod.path}</span>
      <span>{mod.file}{#if mod.detail} · {mod.detail}{/if}</span>
     </div>
     {#if canInspect(mod.mod_id)}
      <button onclick={() => { showDetails = false; oninspect(mod) }}>{t('conflictViewMod')}<IconArrowUpRight size={13}/></button>
     {/if}
    </li>
   {/each}
  </ul>
 </article>
{/snippet}

<style>
 .conflict-section{margin:0 2px 12px;background:var(--surface-muted);border-radius:8px;padding:4px 8px}
 .conflict-header{display:flex;align-items:center;gap:10px;min-width:0;flex-wrap:wrap}
 .conflict-header p,.conflict-scope,.conflict-empty{margin:0;color:var(--muted);font-size:11px;line-height:1.5}
 .conflict-toggle{padding:6px 4px;font-size:11px;font-weight:550;text-align:left}
 .conflict-toggle :global(svg){flex-shrink:0;color:var(--accent)}
 .conflict-toggle :global(.conflicts-present){color:var(--warning-text)}
 .conflict-toggle :global(.conflicts-expanded){transform:rotate(90deg)}
 .conflict-scan{margin-left:auto;padding:5px;color:var(--accent-text)}
 .conflict-error{margin:4px 6px 8px;overflow-wrap:anywhere}
 .conflict-scope{margin-bottom:10px}
 .conflict-toolbar{display:flex;align-items:center;gap:10px;flex-wrap:wrap}
 .conflict-finding button{display:inline-flex;gap:6px;align-items:center;flex-shrink:0}
 .conflict-toolbar input[type='search']{flex:1;min-width:min(100%,180px);padding:8px 10px}
 .conflict-toolbar label{display:flex;align-items:center;gap:5px;font-size:11px;color:var(--muted)}
 .conflict-content{max-height:min(360px,45vh);overflow:auto;scrollbar-gutter:stable;padding:7px 8px 8px}
 .conflict-content p{overflow-wrap:anywhere}
 .conflict-notice{margin:8px 0;padding:8px 10px;background:#ffffff07;border-radius:6px;color:var(--warning-text);font-size:11px;line-height:1.6}
 .conflict-notice li{overflow-wrap:anywhere}
 .conflict-shared{margin-top:8px;padding:8px 10px;border-radius:6px;background:var(--accent-wash);color:var(--text-secondary);font-size:11px}
 .conflict-shared summary{cursor:pointer}
 .conflict-shared ul{display:grid;gap:5px;padding:0;list-style:none}
 .conflict-shared li{display:flex;gap:8px;align-items:baseline;justify-content:space-between}
 .conflict-shared code{overflow-wrap:anywhere}
 .conflict-shared small{flex-shrink:0;color:var(--muted)}
 .conflict-finding,.conflict-assets{border-bottom:1px solid var(--line);padding:12px 0}
 .conflict-assets summary{cursor:pointer;font-size:12px;overflow-wrap:anywhere}
 .conflict-assets summary>strong{display:block;margin:6px 0 0 15px;font-weight:550}
 .conflict-assets .conflict-finding{margin-left:15px}
 .conflict-assets .conflict-finding:last-child{border-bottom:0;padding-bottom:0}
 .conflict-group-label{display:inline-flex;max-width:95%;gap:8px;align-items:baseline;vertical-align:middle;color:var(--muted)}
 .conflict-labels{display:flex;gap:8px;flex-wrap:wrap;color:var(--muted);font-size:11px}
 .conflict-labels span:first-child{color:var(--warning-text)}
 .conflict-labels span.strong:first-child{color:var(--danger-text)}
 .conflict-finding h3{font-size:13px;font-weight:550;margin:8px 0;overflow-wrap:anywhere}
 .conflict-finding ul{list-style:none;padding:0;margin:0}
 .conflict-finding li{display:flex;align-items:center;justify-content:space-between;gap:8px;padding:6px 0}
 .conflict-member{min-width:0;display:grid;gap:3px;font-size:11px;overflow-wrap:anywhere}
 .conflict-member span{color:var(--muted)}
 .conflict-finding button{font-size:11px;padding:4px 8px}
 .conflict-empty{text-align:center;padding:12px}
</style>
