<script lang="ts">
 import { IconX } from '@tabler/icons-svelte';
 import { language, t } from './i18n.svelte';
 import { libraryDate, publishedDate } from './mod-variants';
 import { modOrigin } from './library';
 import ModThumbnail from './ModThumbnail.svelte';
 import type { Mod } from './types';

 let { copies, disabled, error, working, onclose, onview, onuse }:{
  copies: Mod[];
  disabled: boolean;
  error: string;
  working: boolean;
  onclose: () => void;
  onview: (mod: Mod) => void;
  onuse: (mod: Mod) => void;
 } = $props();

 const dateFormat = $derived(new Intl.DateTimeFormat(language.code,{dateStyle:'medium',timeStyle:'short'}));
 const enabledCount = $derived(copies.filter(mod=>mod.enabled).length);
</script>

<div class="modal-head">
 <div><h2 id="mod-variants-title">{t('modCopies')}</h2>{#if copies[0]}<p class="project-name">{copies[0].project}</p>{/if}</div>
 <button class="icon" aria-label={t('close')} disabled={working} onclick={onclose}><IconX size={20}/></button>
</div>
<p class="muted">{t('modCopiesHint')}</p>
{#if working}<p class="muted" role="status">{t('usingModCopy')}</p>{/if}
{#if error}<p class="form-error" role="alert">{error}</p>{/if}
<ul class="mod-versions">
 {#each copies as mod (mod.id)}
  {@const name=mod.name||mod.project}
  {@const added=libraryDate(mod.added_at)}
  {@const published=publishedDate(mod)}
  <li>
   <div class="copy-thumb"><ModThumbnail path={mod.thumbnail} {name}/></div>
   <div class="copy-info">
    <div class="copy-title"><strong>{name}</strong><span class:enabled={mod.enabled}>{t(mod.enabled?'enabled':'disabled')}</span></div>
    <dl>
     <div><dt>{t('version')}</dt><dd>{mod.version||'—'}</dd></div>
     <div><dt>{t('modSource')}</dt><dd>{modOrigin(mod).label||t('localFiles')} · {mod.author||t('unknownAuthor')}</dd></div>
     <div><dt>{t('modAddedAt')}</dt><dd>{#if added}<time datetime={added.toISOString()}>{dateFormat.format(added)}</time>{:else}—{/if}</dd></div>
     {#if published}<div><dt>{t('modPublishedAt')}</dt><dd><time datetime={published.toISOString()}>{dateFormat.format(published)}</time></dd></div>{/if}
    </dl>
    <p class="copy-path">{mod.path}</p>
    {#if mod.enabled&&mod.deployed_path&&mod.deployed_path!==mod.path}
     <p class="copy-path">{t('gameModsFolder')} · {mod.deployed_path}</p>
    {/if}
    <div class="copy-actions">
     <button disabled={disabled} onclick={()=>onview(mod)}>{t('conflictViewMod')}</button>
     {#if !mod.enabled||enabledCount>1}
      <button class="primary" disabled={disabled} onclick={()=>onuse(mod)}>{t('useModCopy')}</button>
     {/if}
    </div>
   </div>
  </li>
 {/each}
</ul>

<style>
 .project-name,.copy-path{margin:5px 0 0;color:var(--muted);font-size:11px;overflow-wrap:anywhere}
 .mod-versions{display:grid;gap:8px;margin:12px 0 0;padding:0;list-style:none}
 .mod-versions li{display:grid;grid-template-columns:84px minmax(0,1fr);gap:12px;padding:10px;border-radius:8px;background:var(--surface-muted)}
 .copy-thumb{height:74px;background:var(--surface-raised);border-radius:6px;overflow:hidden}
 .copy-title{display:flex;align-items:baseline;gap:6px 10px;flex-wrap:wrap;overflow-wrap:anywhere}
 .copy-title span{font-size:10px;color:var(--muted)}
 .copy-title .enabled{color:#a9ccb2}
 .copy-info dl{display:flex;gap:6px 14px;flex-wrap:wrap;padding:0;margin:6px 0;border:0}
 .copy-info dl div{gap:5px;margin:0}
 .copy-info dd{max-width:none;text-align:left}
 .copy-actions{display:flex;gap:6px;flex-wrap:wrap;justify-content:flex-end;margin-top:8px}
 .copy-actions button{padding:5px 8px;font-size:11px}
</style>
