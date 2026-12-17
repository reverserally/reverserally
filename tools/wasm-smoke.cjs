// Install Playwright and Chromium under .tools/wasm-browser before running.
const path=require('node:path');
const {chromium,firefox}=require(path.resolve('.tools/wasm-browser/node_modules/playwright'));
const fs=require('node:fs');
fs.mkdirSync('output',{recursive:true});
const output=fs.mkdtempSync('output/wasm-smoke-');
const url=new URL(process.argv[2]||'http://127.0.0.1:8080/');
url.searchParams.set('verify','');
const browserName=process.env.WASM_BROWSER||'chromium';
if(!['chromium','firefox'].includes(browserName))throw Error('WASM_BROWSER must be chromium or firefox');
// Native race_picker positions in the 1100 x 770 logical menu, relative to its origin.
async function checkSetupLayout(page, root) {
 const menu=page.locator(root);
 for (const [tab, regions] of [
   ['Cars & tracks', [['format',35,85],['tracks',35,240],['drivers',650,85],['ai',650,540]]],
   ['Settings', [['consumables',65,85],['race-rules',65,360],['conditions',570,85],['season',570,420],['track-display',570,515]]],
 ]) {
   await menu.getByRole('button',{name:tab,exact:true}).click();
   const bounds=await menu.boundingBox(), scale=bounds.width/1100;
   for(const [name,x,y] of regions) {
     const panel=await menu.locator('.'+name).boundingBox();
     if (!panel || Math.abs(panel.x-bounds.x-x*scale)>1 || Math.abs(panel.y-bounds.y-y*scale)>1)
       throw Error(root+' diverged from the native '+name+' panel at '+x+', '+y);
   }
 }
 await menu.getByRole('button',{name:'Cars & tracks',exact:true}).click();
}
(async()=>{
 const browser=await ({chromium,firefox}[browserName]).launch({headless:process.env.WASM_BROWSER_HEADED!=='1',...(browserName==='chromium'&&process.env.CHROMIUM?{executablePath:process.env.CHROMIUM}:{}),args:browserName==='chromium'&&process.env.WASM_BROWSER_VULKAN==='1'?['--enable-unsafe-webgpu','--use-angle=vulkan','--enable-features=Vulkan','--disable-vulkan-surface','--disable-gpu-sandbox']:[]});
 let page;
 const messages=[];
 try {
 page=await browser.newPage({viewport:{width:1280,height:800}});
 await page.context().addInitScript(() => { window.raceDiagnostics = true; });
 page.on('console',m=>{messages.push({type:m.type(),text:m.text()});fs.appendFileSync(path.join(output,'browser.log'),m.type()+': '+m.text()+'\n')});
 const errors=[];page.on('pageerror',e=>errors.push(e.message));page.on('console',m=>{if((m.type()==='error'||/^%cERROR%c/.test(m.text()))&&!m.text().includes('404'))errors.push(m.text())});
 await page.addInitScript(()=>{
  let previous='';
  setInterval(()=>{
   const status=document.querySelector('#status');
   const current=JSON.stringify({status:status?.textContent,error:document.querySelector('#error')?.textContent,readiness:{...status?.dataset}});
   if(current!==previous){console.debug('Readiness:',current);previous=current;}
  },1000);
 });
 const playUrl = new URL(url);
 playUrl.searchParams.delete('verify');
 await page.goto(playUrl.href);
 await page.locator('#start:enabled').waitFor({state:'attached'});
 await page.screenshot({path:path.join(output,'home.png')});
 await page.getByRole('button',{name:'Race',exact:true}).click();
 await checkSetupLayout(page,'#setup');
 await page.locator('#setup [data-page=home]').click();
 await page.locator('#open-room').click();
 await page.locator('#host-edit').click();
 await checkSetupLayout(page,'#room-editor');
 await page.locator('#room-rules-tab').click();
 await page.locator('#room-points-tab').click();
 await page.locator('#room-points-pane [data-close]').click();
 await page.locator('#room-cancel').click();
 await page.locator('#leave-lobby').click();
 await page.getByRole('button',{name:'Race',exact:true}).click();
 await page.locator('#setup .track-buttons button').nth(1).click();
 await page.getByRole('button',{name:'Choose driver 2 car',exact:true}).click();
 await page.locator('#pick-pack').selectOption({label:'ReverseRally'});
 await page.locator('#pick-cars').selectOption({label:'Pip'});
 await page.waitForFunction(()=>document.querySelector('#pick-preview').naturalWidth>0);
 await page.screenshot({path:path.join(output,'car-picker.png')});
 await page.locator('#pick-choose').click();
 await page.locator('#skill-mode').selectOption('profiles'); // The reference classification uses fixed skill 90.
 await page.locator('#laps').fill('4');
 await page.getByRole('button',{name:'Remove A04',exact:true}).click();
 await page.getByRole('button',{name:'Remove A03',exact:true}).click();
 await page.locator('#setup [data-page=home]').click();
 await page.locator('[data-page=options]').click();
 await page.locator('[data-category=sound]').click();
 await page.locator('#volume').fill('35');
 await page.locator('[data-category=display]').click();
 await page.locator('#display').getByRole('button',{name:'HUD',exact:true}).click();
 await page.reload();
 await page.locator('#start:enabled').waitFor({state:'attached'});
 if (await page.locator('#laps').inputValue() !== '4' || await page.locator('#opponents').inputValue() !== '1' ||
     await page.locator('#volume').inputValue() !== '35' || await page.locator('#hud').isChecked())
   throw Error('Reload lost saved race or presentation settings');
 const chosenTrack = await page.locator('#track option:checked').textContent();
 await page.getByRole('button',{name:'Race',exact:true}).click();
 await page.waitForFunction(() => Array.from(document.querySelectorAll('.driver-car img')).every(img => img.naturalWidth > 0));
 await page.screenshot({path:path.join(output,'race-setup.png')});
 await page.locator('[data-tab=rules]').click();
 await page.screenshot({path:path.join(output,'race-settings.png')});
 await page.locator('[data-tab=cars]').click();
 await page.locator('#setup [data-page=home]').click();
 await page.locator('[data-page=options]').click();
 await page.screenshot({path:path.join(output,'settings.png')});
 await page.locator('[data-category=display]').click();
 await page.locator('#display').getByRole('button',{name:'HUD',exact:true}).click();
 await page.locator('#options [data-page=home]').click();
 await page.getByRole('button',{name:'Race',exact:true}).click();
 await page.locator('#laps').fill('1');
 await page.evaluate(() => {
   window.startedRaceSounds = 0;
   const original = AudioBufferSourceNode.prototype.start;
   AudioBufferSourceNode.prototype.start = function (...args) {
     window.startedRaceSounds++;
     return original.apply(this, args);
   };
 });
 await page.locator('#start').click();
 await page.waitForFunction(name => document.querySelector('#error').textContent || document.querySelector('#status').textContent.includes('Paused \u00b7 ' + name), chosenTrack, {timeout:120000});
 const launchError = await page.locator('#error').textContent();
 if (launchError) throw Error(launchError);
 await page.screenshot({path:path.join(output,'briefing.png')});
 await page.locator('#release').click();
 await page.locator('#lights').waitFor();
 await page.screenshot({path:path.join(output,'countdown.png')});
 await page.locator('#leaderboard').waitFor();
 await page.waitForFunction(() => JSON.parse(document.querySelector('#state').textContent).tick >= 25 && window.startedRaceSounds > 0, {}, {timeout:60000});
 await page.screenshot({path:path.join(output,'bundled-race.png')});
 // Park the human on the grid. The AI must win by crossing every gate, then
 // the native finish window must expire before the human can be classified DNF.
 await page.waitForFunction(() => document.querySelector('#status').textContent.includes('AI 1 finished first'), {}, {timeout:300000});
 await page.locator('#complete').waitFor({timeout:480000});
 await page.keyboard.press('Enter');
 const results = page.locator('#results');
 await results.waitFor({state:'visible', timeout:480000});
 const rows = await results.locator('tbody tr').evaluateAll(items =>
   items.map(row => Array.from(row.cells, cell => cell.textContent)));
 const [winner, dnf] = rows;
 if (rows.length !== 2 || winner[0] !== '1' || winner[2] !== 'AI 1Pip' || winner[3] !== '99.02 kph' ||
     winner[4] !== '0:27.63L1 (+1)' || winner[5] !== '11 p' || dnf[0] !== '-' || dnf[2] !== 'PlayerMarshal' ||
     dnf[3] !== 'DNF' || dnf[4] !== '-' || dnf[5] !== '0 p' || await page.locator('#result-distance').textContent() !== '1 lap / 0.760 km') {
   throw Error('Unexpected circuit classification: ' + JSON.stringify(rows));
 }
 const finish = JSON.parse(await page.locator('#state').textContent());
 if (!finish.complete || finish.tick !== 8763) throw Error('Results appeared before the race finished');
 await page.screenshot({path:path.join(output,'race-results.png')});
 await page.setViewportSize({width:720,height:600});
 await page.waitForFunction(() => {
   const bounds = document.querySelector('#back').getBoundingClientRect();
   return bounds.width > 0 && bounds.height > 0 && bounds.left >= 0 && bounds.top >= 0 &&
     bounds.right <= innerWidth && bounds.bottom <= innerHeight;
 }, null, {timeout:5000});
 await page.screenshot({path:path.join(output,'small-standings.png')});
 await page.setViewportSize({width:1280,height:800});
 await results.getByRole('button', {name:'Restart'}).click();
 await results.waitFor({state:'hidden'});
 await page.waitForFunction(() => {
   const state = JSON.parse(document.querySelector('#state').textContent);
   return !state.complete && state.paused && state.tick === 0;
 });
 await page.getByRole('button', {name:'Start race'}).click();
 await page.waitForFunction(() => JSON.parse(document.querySelector('#state').textContent).tick > 0);
 await page.keyboard.press('Escape');
 await page.locator('#pause').waitFor();
 await page.screenshot({path:path.join(output,'pause.png')});
 await page.locator('#pause-options').click();
 await page.locator('#display').getByRole('button',{name:'HUD style',exact:true}).click();
 await page.locator('#options [data-page=home]').click();
 await page.locator('#leaderboard').waitFor({state:'hidden'});
 await page.locator('#end').click();
 await page.locator('#yes').click();
 await results.waitFor({state:'visible'});
 const earlyPositions = await results.locator('tbody tr td:first-child').allTextContents();
 if (earlyPositions.length !== 2 || !earlyPositions.every(p => p === '-')) throw Error('Early finish retained the previous winner');
 await page.locator('#back').click();
 await page.locator('#start:enabled').waitFor({state:'attached'});
 if (await page.locator('#track option:checked').textContent() !== chosenTrack)
   throw Error('Returning to race setup lost the track');
 // Solo distance races keep the human-only simulation horizon.
 await page.getByRole('button',{name:'Remove A02',exact:true}).click();
 await page.locator('#distance').selectOption('kilometers');
 await page.locator('#reverse').check();
 await page.locator('[data-tab=rules]').click();
 await page.locator('#weather').selectOption('fixed');
 await page.getByRole('button',{name:'Decrease Weather',exact:true}).click();
 await page.getByRole('button',{name:'Decrease Starting time',exact:true}).click();
 await page.locator('#start').click();
 await page.waitForFunction(() => document.querySelector('#status').textContent.startsWith('Paused'), {}, {timeout:120000});
 await page.locator('#release').click();
 await page.waitForFunction(() => JSON.parse(document.querySelector('#state').textContent).tick > 0);
 await page.goto(url.href);
 await page.locator('#start').waitFor();
 await page.locator('#start:enabled').waitFor({state:'attached'});
 await page.locator('#start').click();
 await page.waitForFunction(()=>document.querySelector('#evidence').textContent,{},{timeout:120000});
 console.log('parity',await page.locator('#evidence').textContent());
 const command = value => page.evaluate(async value => {
   const {raceBindings} = await import('./wasm-runtime.js');
   (await raceBindings()).command(value);
 }, value);
 await command(4);
 await page.waitForFunction(()=>document.querySelector('#evidence').textContent.includes('render_preserved_state'),{},{timeout:120000});
 await page.evaluate(()=>new Promise(resolve=>{let n=0;const step=()=>++n>=20?resolve():requestAnimationFrame(step);requestAnimationFrame(step)}));
 await page.waitForFunction(()=>document.querySelector('#state').dataset.fpsUpdated==='true');
 const camera=()=>page.locator('#camera').textContent().then(JSON.parse);
 const originalCamera=await camera();
 const effects=()=>page.locator('#state').evaluate(e=>({...e.dataset}));
 const originalEffects=await effects();
 if(Number(originalEffects.smokeSegments)<=0||Number(originalEffects.dustSegments)<=0)throw Error('Scripted smoke/dust did not render');
 if(originalEffects.shadowMapSize!=='2048'||!originalEffects.shadowProjection)throw Error('Desktop Full shadows were not prepared');
 if(originalEffects.preparingEffects!=='0')throw Error('Effect preparation entities survived loading');
 const views=JSON.parse(await page.locator('#evidence').textContent()).view_checks;
 await page.setViewportSize({width:800,height:900});
 await page.waitForFunction(aspect=>JSON.parse(document.querySelector('#camera').textContent).aspect!==aspect,originalCamera.aspect);
 const resizedCamera=await camera();
 if(resizedCamera.fov===originalCamera.fov)throw Error('Camera did not adapt to canvas aspect');
 await page.setViewportSize({width:1280,height:800});
 await page.waitForFunction(aspect=>JSON.parse(document.querySelector('#camera').textContent).aspect===aspect,originalCamera.aspect);
 if(JSON.stringify(await camera())!==JSON.stringify(originalCamera))throw Error('Camera framing did not restore after resize');
 if((await effects()).shadowProjection!==originalEffects.shadowProjection)throw Error('Camera resize moved the world shadow projection');
 await command(6);
 await page.waitForFunction(previous=>JSON.parse(document.querySelector('#evidence').textContent).view_checks>previous,views);
 await command(5);
 await page.waitForFunction(()=>document.querySelector('#capture').textContent,{},{timeout:30000});
 fs.writeFileSync(path.join(output,'gpu.png'),Buffer.from(await page.locator('#capture').textContent(),'hex'));
 await page.screenshot({path:path.join(output,'scripted.png')});
 const state=()=>page.locator('#state').textContent().then(JSON.parse);
 const before=await state();
 await page.keyboard.press('Enter');await page.keyboard.down('ArrowUp');
 await page.waitForFunction(()=>JSON.parse(document.querySelector('#state').textContent).tick>=700);
 await page.keyboard.up('ArrowUp');await page.keyboard.press('Escape');
 await page.waitForFunction(()=>JSON.parse(document.querySelector('#state').textContent).paused);
 const paused=await state();
 await page.evaluate(()=>new Promise(resolve=>{let n=0;const step=()=>++n>=20?resolve():requestAnimationFrame(step);requestAnimationFrame(step)}));
 const held=await state();if(held.tick!==paused.tick)throw Error('Pause advanced simulation');
 if(JSON.stringify(before.human)===JSON.stringify(held.human))throw Error('Human did not move');
 await page.locator('#resume').click();await page.waitForFunction(()=>!JSON.parse(document.querySelector('#state').textContent).paused);
 await page.locator('#game').evaluate(c=>c.blur());
 await page.waitForFunction(()=>JSON.parse(document.querySelector('#state').textContent).paused);
 const blurred=await state();
 await page.locator('#restart').click();await page.locator('#yes').click();await page.waitForFunction(()=>JSON.parse(document.querySelector('#state').textContent).tick===0);
 const restarted=await state();
 const resetEffects=await effects();
 if(Number(resetEffects.smokeSegments)!==0||Number(resetEffects.dustSegments)!==0||Number(resetEffects.clouds)!==0)throw Error('Restart retained smoke or dust');
 await page.evaluate(()=>new Promise(resolve=>{let n=0;const step=()=>++n>=20?resolve():requestAnimationFrame(step);requestAnimationFrame(step)}));
 const initial=await state();if(initial.tick!==0||!initial.paused)throw Error('Restart did not remain stopped');
 await page.locator('#release').click();
 await page.waitForFunction(()=>document.querySelector('#status').textContent.startsWith('Countdown'));
 const countdown=await state();if(countdown.tick!==0||countdown.paused)throw Error('Countdown advanced physics');
 await page.keyboard.press('Escape');await page.waitForFunction(()=>JSON.parse(document.querySelector('#state').textContent).paused);
 await page.locator('#restart').click();await page.locator('#yes').click();await page.waitForFunction(()=>JSON.parse(document.querySelector('#state').textContent).tick===0);
 await page.screenshot({path:path.join(output,'restarted.png')});
 const failure=await browser.newPage();
 await failure.addInitScript(()=>Object.defineProperty(navigator,'gpu',{value:undefined}));
 const failedUrl=new URL(url);failedUrl.searchParams.delete('renderer');
 await failure.goto(failedUrl.href);
 await failure.waitForFunction(()=>document.querySelector('#error').textContent);
 const startupError=await failure.locator('#error').textContent();
 if(!startupError.includes('WebGPU is unavailable'))throw Error('Startup error lost its message');
 await failure.close();
 const legacy=await browser.newPage();
 const legacyUrl=new URL(url);legacyUrl.searchParams.set('renderer','webgl2');
 await legacy.goto(legacyUrl.href);
 await legacy.waitForFunction(()=>document.querySelector('#error').textContent);
 if(!(await legacy.locator('#error').textContent()).includes('Renderer selection has been removed'))throw Error('Legacy renderer selector was not rejected');
 await legacy.close();
 const result={circuit_finish:{tick:finish.tick,rows},effects:originalEffects,restart_effects:resetEffects,camera:originalCamera,resized_camera:resizedCamera,fps_counter_updated:true,browser:browserName,renderer:'webgpu',startup_error:startupError,parity:JSON.parse(await page.locator('#evidence').textContent()),scripted:before,driven:paused,paused:held,focus_loss:blurred,restarted,countdown,errors};
 fs.writeFileSync(path.join(output,'result.json'),JSON.stringify(result,null,2));console.log(JSON.stringify(result));
 if(errors.length)throw Error(errors.join('\n'));
 }catch(error){
 if(page){
  const fault=await page.evaluate(()=>({status:document.querySelector('#status')?.textContent,error:document.querySelector('#error')?.textContent,readiness:{...document.querySelector('#status')?.dataset}})).catch(()=>null);
  console.error('Browser fault:',JSON.stringify(fault));
  fs.writeFileSync(path.join(output,'failure.json'),JSON.stringify({error:String(error),fault,messages},null,2));
  await page.screenshot({path:path.join(output,'failure.png'),timeout:10000}).catch(()=>{});
 }
 throw error;
 }finally{await browser.close();console.log('Artifacts:',output)}
})().catch(e=>{console.error(e);process.exitCode=1});
