import { expect, test, type Page } from '@playwright/test';

const copies = [
 {id:'original',name:'Ivory Chair',author:'Original maker',version:'1.0',project:'IvoryChair',path:'C:/Library/ivory-original',enabled:true,added_at:Date.parse('2026-12-01T10:15:00Z'),metadata:{'curseforge.json':{Download:{file:{fileDate:'2026-11-30T11:00:00Z'}}}}},
 {id:'revised',name:'Ivory Chair',author:'Variant maker',version:'2.0',project:'ivorychair',path:'C:/Library/ivory-revised',enabled:false,added_at:Date.parse('2026-12-10T22:05:00Z')},
 {id:'different',name:'Ivory Chair',author:'Different project',version:'3.0',project:'IvoryChairAlt',path:'C:/Library/ivory-alt',enabled:false},
].map(mod=>({...mod,description:'Example chair',managed:true,thumbnail:`${mod.id}.png`,source:''}));

async function desktop(page:Page, bothEnabled=false){
 await page.addInitScript(({copies,bothEnabled})=>{
  const w=window as any;
  w.isTauri=true;
  w.switches=[];
  if(bothEnabled)copies[1].enabled=true;
  w.__TAURI_INTERNALS__={
   transformCallback:()=>0,
   convertFileSrc:(path:string)=>`/variant-thumbnails/${path}`,
   invoke:async(cmd:string,args:{id:string})=>{
    if(cmd==='snapshot')return{mods:copies,warnings:[],settings:{mods_dir:'C:/Game/Mods',library_dir:'C:/Library'}};
    if(cmd==='pending_links')return[];
    if(cmd==='load_nexus_api_key'||cmd==='load_curseforge_api_key')return 'LOCAL_TEST';
    if(cmd==='scan_mod_conflicts'){
     const active=copies.slice(0,2).filter(mod=>mod.enabled);
     const findings=active.length===2?[{kind:'project',level:'conflict',target:'IvoryChair',mods:active.map(mod=>({mod_id:mod.id,name:mod.name,path:mod.path,file:'mod_manifest.json',detail:''}))}]:[];
     return{mods_scanned:active.length,findings,warnings:[],legacy_without_enabler:0,omitted:0,omitted_warnings:0};
    }
    if(cmd==='use_mod_variant'){
     w.switches.push(args.id);
     for(const mod of copies.slice(0,2))mod.enabled=mod.id===args.id;
     return args.id;
    }
    return null;
   }
  };
 },{copies,bothEnabled});
 await page.route('**/variant-thumbnails/**',route=>route.fulfill({contentType:'image/png',body:Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jRZkAAAAASUVORK5CYII=','base64')}));
 await page.goto('/');
 await expect(page.locator('.mod-row')).toHaveCount(2);
}

test('groups the project copies, exposes images and exact dates, and changes only after a choice',async({page})=>{
 await desktop(page);
 const card=page.locator('.mod-card').filter({hasText:'Original maker'});
 await expect(card.getByRole('switch')).toHaveAttribute('aria-checked','true');
 await card.getByRole('button',{name:'2 copies'}).click();
 const dialog=page.getByRole('dialog',{name:'Mod copies'});
 await expect(dialog.getByRole('listitem')).toHaveCount(2);
 const older=dialog.getByRole('listitem').filter({hasText:'Original maker'});
 await expect(older.getByText('Published',{exact:true})).toBeVisible();
 await expect(older.locator('time[datetime="2026-11-30T11:00:00.000Z"]')).toBeVisible();
 const newer=dialog.getByRole('listitem').filter({hasText:'Variant maker'});
 await expect(newer.getByRole('img',{name:'Ivory Chair'})).toBeVisible();
 await expect(newer).toContainText('2.0');
 await expect(newer).toContainText('Local files');
 await expect(newer).toContainText('C:/Library/ivory-revised');
 await expect(newer.locator('time')).toHaveAttribute('datetime','2026-12-10T22:05:00.000Z');
 await expect(newer.locator('time')).toHaveText(/\d+:\d{2}/);
 await newer.getByRole('button',{name:'View mod'}).click();
 await expect(page.locator('.mod-row.selected')).toContainText('Variant maker');
 expect(await page.evaluate(()=>(window as any).switches)).toEqual([]);

 await page.getByRole('button',{name:'2 copies'}).click();
 await newer.getByRole('button',{name:'Use this copy'}).click();
 await expect(dialog).toHaveCount(0);
 await expect(page.locator('.mod-card').filter({hasText:'Variant maker'}).getByRole('switch')).toHaveAttribute('aria-checked','true');
 expect(await page.evaluate(()=>(window as any).switches)).toEqual(['revised']);
 await page.getByRole('button',{name:'2 copies'}).click();
 await expect(dialog.getByRole('listitem').filter({hasText:'Original maker'})).toContainText('Disabled');
 await expect(newer).toContainText('Enabled');
});

test('Fix for two enabled copies opens the same comparison picker',async({page})=>{
 await desktop(page,true);
 await page.getByRole('button',{name:'Fix conflicts for Ivory Chair'}).click();
 const dialog=page.getByRole('dialog',{name:'Mod copies'});
 await expect(dialog.getByRole('button',{name:'Use this copy'})).toHaveCount(2);
 await dialog.getByRole('listitem').filter({hasText:'Original maker'}).getByRole('button',{name:'Use this copy'}).click();
 await expect(dialog).toHaveCount(0);
 await expect(page.locator('.mod-conflict-badge')).toHaveCount(0);
 expect(await page.evaluate(()=>(window as any).switches)).toEqual(['original']);
});
