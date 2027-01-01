import { expect, test, type Page } from '@playwright/test';

const mods = [
 {id:'a',name:'Same name',project:'FurnitureA',path:'C:/Library/A'},
 {id:'b',name:'Same name',project:'FurnitureB',path:'C:/Library/B'},
 {id:'c',name:'Unrelated mod',project:'Curtains',path:'C:/Library/C'},
].map(mod=>({...mod,author:`Creator ${mod.id}`,version:'1',description:'',managed:true,enabled:true,thumbnail:null,source:''}));
const affected = mods.slice(0,2);
const findings = [
 {kind:'patch',level:'conflict',target:'Object[Id=Desk].Price',mods:affected.map((mod,index)=>({mod_id:mod.id,name:mod.name,path:`C:/Game/Mods/${mod.id}`,file:'non_ufs/JsonPatch/Object_patch.json',detail:`Override ${10+index}`}))},
 {kind:'asset',level:'overlap',target:'/game/furniture/chair',mods:affected.map(mod=>({mod_id:mod.id,name:mod.name,path:`C:/Game/Mods/${mod.id}`,file:'mod.pak',detail:''}))},
 {kind:'asset',level:'overlap',target:'/game/furniture/table',mods:affected.map(mod=>({mod_id:mod.id,name:mod.name,path:`C:/Game/Mods/${mod.id}`,file:'mod.pak',detail:''}))},
];

async function desktop(page:Page, fail = false, stockOnly = false) {
 await page.addInitScript(({mods,findings,fail,stockOnly})=>{
  const w = window as any;
  w.isTauri=true;
  w.conflictCalls=0;
  w.activationCalls=[];
  w.__TAURI_INTERNALS__={transformCallback:()=>0,invoke:async(cmd:string,args:{id:string;enabled:boolean})=>{
   if(cmd==='snapshot')return {mods,settings:{mods_dir:'C:/Game/Mods',library_dir:'C:/Library'},warnings:[]};
   if(cmd==='pending_links')return [];
   if(cmd==='set_mod_enabled'){
    w.activationCalls.push(args);
    if(w.failFix)throw new Error('Could not disable the mod');
    const mod=mods.find(mod=>mod.id===args.id)!;
    mod.enabled=args.enabled;
    return mod.id;
   }
   if(cmd==='scan_mod_conflicts'){
    w.conflictCalls++;
    await new Promise<void>(resolve=>{w.finishConflictScan=resolve});
    if(fail&&w.conflictCalls===1)throw new Error('Scan stopped');
    const clean=fail||!mods[0].enabled||!mods[1].enabled||stockOnly;
    const shared_dependencies=stockOnly?[{target:'/game/characters/skeletons/sk_base',mods:2}]:[];
    return {mods_scanned:mods.filter(mod=>mod.enabled).length,findings:clean?[]:findings,warnings:clean?[]:['Unreadable index'],legacy_without_enabler:0,omitted:0,omitted_warnings:0,shared_dependencies};
   }
   return null;
  }};
 },{mods,findings,fail,stockOnly});
 await page.goto('/');
 await expect(page.locator('.mod-row')).toHaveCount(3);
 await page.getByRole('button',{name:'Skip for now',exact:true}).click();
}

async function finishScan(page:Page,count:number){
 await expect.poll(()=>page.evaluate(()=>(window as any).conflictCalls)).toBe(count);
 await page.evaluate(()=>(window as any).finishConflictScan());
}

test('scans in All mods, flags cards and shows evidence inline',async({page})=>{
 await desktop(page);
 const report=page.getByRole('region',{name:'Mod conflicts'});
 await expect(report.getByText('Scanning enabled mods…')).toBeVisible();
 await expect(report.getByRole('button',{name:'Check mod conflicts'})).toBeDisabled();
 await finishScan(page,1);
 await expect(page.locator('.mod-conflict-badge')).toHaveCount(2);
 await expect(page.getByRole('dialog',{name:'Mod conflicts'})).toHaveCount(0);
 const disclosure=report.getByRole('button',{name:'Mod conflicts',exact:true});
 await disclosure.click();
 await report.locator('summary').filter({hasText:'Unreal asset'}).click();
 await expect(report.getByText('/game/furniture/chair')).toBeVisible();
 await expect(report.getByText('/game/furniture/table')).toBeVisible();
 await expect(report.getByText('Override 11')).toBeVisible();
 await report.getByText('Scan warnings (1)').click();
 await expect(report.getByText('Unreadable index')).toBeVisible();
 await report.getByRole('checkbox',{name:'Likely conflicts only'}).check();
 await expect(report.getByText('/game/furniture/chair')).toHaveCount(0);
 await report.getByRole('searchbox').fill('no match');
 await expect(report.getByText('No findings match your filters.')).toBeVisible();
 await report.getByRole('searchbox').fill('Desk');
 await report.getByRole('button',{name:'View mod'}).nth(1).click();
 await expect(disclosure).toHaveAttribute('aria-expanded','false');
 await expect(page.locator('.mod-row.selected')).toContainText('Creator b');
});

test('shared stock dependencies stay in the report without flagging cards',async({page})=>{
 await desktop(page,false,true);
 await finishScan(page,1);
 const report=page.getByRole('region',{name:'Mod conflicts'});
 await expect(report.getByRole('status')).toContainText('Findings: 0');
 await expect(page.locator('.mod-conflict-badge')).toHaveCount(0);
 await report.getByRole('button',{name:'Mod conflicts',exact:true}).click();
 await report.getByText('Shared ModKit dependencies (1)').click();
 await expect(report.getByText('/game/characters/skeletons/sk_base',{exact:true})).toBeVisible();
});

test('retry after a scan error reports a clear library without an old result',async({page})=>{
 await desktop(page,true);
 const report=page.getByRole('region',{name:'Mod conflicts'});
 await finishScan(page,1);
 await expect(report.getByRole('alert')).toHaveText('Scan stopped');
 await report.getByRole('button',{name:'Scan again'}).click();
 await finishScan(page,2);
 await report.getByRole('button',{name:'Mod conflicts',exact:true}).click();
 await expect(report.getByText('No conflicts found in the scanned content.')).toBeVisible();
});

test('library status filters flagged mods and refreshes the badges after disabling one',async({page})=>{
 await desktop(page);
 await finishScan(page,1);
 const status=page.getByRole('combobox',{name:'Status',exact:true});
 await status.selectOption('conflicts');
 await expect(page.locator('.mod-row')).toHaveCount(2);
 await page.getByRole('switch',{name:'Disable mod: Same name'}).first().click();
 await finishScan(page,2);
 await expect(page.locator('.mod-row')).toHaveCount(0);
 await status.selectOption('all');
 await expect(page.locator('.mod-row')).toHaveCount(3);
 await expect(page.locator('.mod-conflict-badge')).toHaveCount(0);
});

test('Fix is on the affected card and disables only the selected conflicting mod',async({page})=>{
 await desktop(page);
 await finishScan(page,1);
 const kept=page.locator('.mod-card').filter({hasText:'Creator a'});
 const other=page.locator('.mod-card').filter({hasText:'Creator b'});
 await expect(kept.locator('.mod-conflict-badge')).toContainText('Likely conflict');
 await expect(kept.locator('.mod-conflict-badge')).toContainText('Same name');
 await expect(page.locator('.mod-card').filter({hasText:'Unrelated mod'}).getByRole('button',{name:/fix conflicts/i})).toHaveCount(0);
 await kept.getByRole('button',{name:'Fix conflicts for Same name'}).click();
 const dialog=page.getByRole('dialog',{name:'Resolve mod conflict'});
 await expect(dialog.getByRole('listitem')).toHaveCount(2);
 await expect(dialog.getByRole('listitem').filter({hasText:'C:/Game/Mods/a'}).getByRole('button')).toHaveText('Disable this mod');
 expect(await page.evaluate(()=>(window as any).activationCalls)).toEqual([]);
 await dialog.getByRole('listitem').filter({hasText:'C:/Game/Mods/b'}).getByRole('button',{name:'Disable Same name'}).click();
 await finishScan(page,2);
 await expect(dialog).toHaveCount(0);
 await expect(kept.getByRole('switch')).toHaveAttribute('aria-checked','true');
 await expect(other.getByRole('switch')).toHaveAttribute('aria-checked','false');
 await expect(page.locator('.mod-conflict-badge')).toHaveCount(0);
 expect(await page.evaluate(()=>(window as any).activationCalls)).toEqual([{id:'b',enabled:false}]);
});

test('a failed card fix stays open for a retry or cancellation',async({page})=>{
 await desktop(page);
 await finishScan(page,1);
 await page.evaluate(()=>{(window as any).failFix=true});
 await page.getByRole('button',{name:'List view',exact:true}).click();
 const card=page.locator('.mod-card').filter({hasText:'Creator a'});
 await card.getByRole('button',{name:'Fix conflicts for Same name'}).click();
 const dialog=page.getByRole('dialog',{name:'Resolve mod conflict'});
 await dialog.getByRole('listitem').filter({hasText:'C:/Game/Mods/a'}).getByRole('button').click();
 await expect(dialog.getByRole('alert')).toHaveText('Could not disable the mod');
 await finishScan(page,2);
 await expect(dialog.getByRole('listitem')).toHaveCount(2);
 await expect(card.getByRole('switch')).toHaveAttribute('aria-checked','true');
 await page.keyboard.press('Escape');
 await expect(dialog).toHaveCount(0);
});
