(() => {
'use strict';
const D = window.Daily, $ = selector => document.querySelector(selector), key = 'zak.daily.v1';
const desktop = window.zakDesktop;
const mac = desktop?.platform==='darwin' || /Mac/.test(navigator.platform);
const texts = ['一','二','三','四','五','六','日'];
const actions = {
  timer:'M21 14a9 9 0 1 1-18 0 9 9 0 1 1 18 0M10 2h4M12 2v3M12 14l3-4M18 7l2-2',
  spark:'M10 4Q9 12 2 13q7 1 8 9 1-8 8-9-7-1-8-9ZM18 2v6M15 5h6',
  repeat:'M4 12V9q0-3 3-3h13l-3-3m3 3-3 3m3 3v3q0 3-3 3H4l3 3m-3-3 3-3',
  bell:'M5 16h14l-1.5-3V9a5.5 5.5 0 1 0-11 0v4zM10 20h4M12 2v1',
  search:'M20 20l-4.8-4.8 M17 10.5a6.5 6.5 0 1 1-13 0 6.5 6.5 0 1 1 13 0',
  settings:'M9.4 4 10 2h4l.6 2 2 .9 2-.9 2.4 3.6-1.5 1.7.5 2.5 1.6 1.2-1.3 4-2.3.1-1.7 1.6.1 2.1-4.4 1.1-1.1-2-2.3-.6-2 1-3-3.3.9-2.1-.6-2.3L2 11.4l1-4.1 2.5-.1 1.4-1.6L7 4.2z M15.4 12a3.4 3.4 0 1 1-6.8 0 3.4 3.4 0 1 1 6.8 0',
  left:'M15 6l-6 6 6 6',right:'M9 6l6 6-6 6',down:'M6 9l6 6 6-6',
  plus:'M5 12h14M12 5v14', close:'M6 6l12 12M6 18 18 6',check:'M5 12l4.5 4.5L19 7',
  sort:'M8 4v16M4 8l4-4 4 4M16 20V4M12 16l4 4 4-4',
  clock:'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 7v5l3 2',
  star:'M12 2.6l3 6 6.6 1-4.8 4.7 1.1 6.6-5.9-3.1-5.9 3.1 1.1-6.6-4.8-4.7 6.6-1z',
  trash:'M4 6h16M9 6V3h6v3M6 6l1 15h10l1-15M10 10v7M14 10v7',
  list:'M4 5l1.5 1.5L8 4m3 1h9M4 12l1.5 1.5L8 11m3 1h9M4 19l1.5 1.5L8 18m3 1h9',
  grid:'M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z',
  stats:'M4 20v-8h3v8zM11 20V4h3v16zM18 20V9h3v11z',
  calendar:'M3 7q0-2 2-2h14q2 0 2 2v12q0 2-2 2H5q-2 0-2-2zM3 10h18M8 3v4m8-4v4M8 14h.2m3.8 0h.2m3.8 0h.2M8 17h.2m3.8 0h.2',
  note:'M5 3h14v13l-5 5H5zM14 21v-5h5M9 8h6m-6 4h4',
  edit:'M4 16 16 4q1.5-1.5 3 0l1 1q1.5 1.5 0 3L8 20l-5 1zM14 6l4 4',
  download:'M12 3v12m-5-5 5 5 5-5M4 15v5h16v-5',upload:'M12 15V3m-5 5 5-5 5 5M4 15v5h16v-5',
  circle:'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M8 12l3 3 5-6'
};
const svg = (name,size=18) => `<svg aria-hidden="true" width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="${actions[name]}"/></svg>`;
const esc = s=>String(s).replace(/[&<>"']/g,ch=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[ch]));
const iconBtn = (name,action,label,val='',extra='')=>`<button type="button" class="icon-btn ${extra}" data-action="${action}" data-value="${val}" title="${esc(label)}" aria-label="${esc(label)}">${svg(name)}</button>`;
const dayName = s => texts[(D.asDate(s).getDay()+6)%7];
const short = s => `${Number(s.slice(5,7))}月${Number(s.slice(8))}日`;
const todayKey = () => D.format(new Date());
let today = todayKey(), selected = today, month = D.monthStart(today);
let page = 'tasks', cat = '', filter = 'all', sort='time', collapsed=false, state, readOnly=false;
const dialog = $('#dialog');
$('#key').textContent = mac?'⌘ K':'Ctrl K';
document.querySelectorAll('[data-icon]').forEach(el=>el.outerHTML=svg(el.dataset.icon,20));
function warn(message) { $('#warning').hidden=false; $('#warning').textContent=message; }
function read() {
  let raw;
  try { raw=localStorage.getItem(key); }
  catch { warn('当前环境无法保存数据，关闭前请在设置中导出备份。'); return D.fresh(); }
  if (!raw) return D.fresh();
  try { return D.validate(JSON.parse(raw)); }
  catch { readOnly=true; warn('本机数据无法读取，原文件已保留。请从设置导出原始文件，或导入有效备份。'); return D.fresh(); }
}
state=read();
function persist() {
  if (!readOnly) {
    try { localStorage.setItem(key, JSON.stringify(state)); $('#warning').hidden=true; }
    catch {warn('保存失败。请保持当前页面打开，并在设置中导出数据。');}
  }
  render();
}
let undo, toastTimer;
function toast(message, back) {
  clearTimeout(toastTimer);
  undo=back;
  const t=$('#toast');
  t.hidden=false;
  t.innerHTML=esc(message)+(back?'<button data-action="undo">撤销</button>':'');
  toastTimer=setTimeout(()=>{ t.hidden=true; undo=null; },back?6500:2800);
}
function navigate(p) {
  showBoard=false;
  page=p;
  document.body.dataset.page=p;
  window.scrollTo(0,0);
  render();
}
function go(date) {
  if (!D.validDate(date)) return;
  selected=date; month=D.monthStart(date); filter='all'; collapsed=false;
  navigate('tasks');
}
function render() {
  if (!state.categories.some(c=>c.id===cat)) cat='';
  clashes=P.conflicts(state.tasks);
  const byDay=new Map();
  for(const t of state.tasks) {
    if (!byDay.has(t.date)) byDay.set(t.date,[]);
    byDay.get(t.date).push(t);
  }
  const day=byDay.get(selected)||[], {done,total,left,percent}=D.stats(day);
  const isToday=selected===today;
  const date=short(selected);
  $('#banner').innerHTML=`<div class="banner-copy">
    <h1>${date}<span>星期${dayName(selected)}</span>${isToday?'':'<button class="return" data-action="today">今天</button>'}</h1>
    <div class="progress-text">${isToday?'今日':'当日'}已完成 <b>${done}</b> / ${total} 项 <span></span>${total?left?`还剩 ${left} 项`:'全部完成':'暂无安排'}</div>
    <div class="progress" role="progressbar" aria-label="完成率" aria-valuemin="0" aria-valuemax="100" aria-valuenow="${percent}"><div style="width:${percent}%"></div></div></div>`;
  function dayCell(d, mini=false) {
    if(!D.validDate(d))return '<span></span>';
    const entries=byDay.get(d), marked = entries?.length;
    return `<button class="day ${d===today?'today':''} ${d===selected?'selected':''} ${!mini&&month.slice(0,7)!==d.slice(0,7)?'outside':''}" data-action="date" data-value="${d}" aria-pressed="${selected===d}" aria-label="${d} ${marked||0}项">${mini?`<small>${dayName(d)}</small>`:''}<span>${Number(d.slice(8))}</span>${marked?'<i></i>':''}</button>`;
  }
  $('#week').innerHTML=Array.from({length:7},(_,i)=>dayCell(D.shift(D.monday(selected),i),true)).join('');
  $('#calendar').innerHTML=`<div class="line"><h2>${month.slice(0,4)}年${+month.slice(5,7)}月</h2>
    <div class="arrows">${iconBtn('left','month','上个月','-1')}<button data-action="today" class="now" title="回到今天">今</button>${iconBtn('right','month','下个月','1')}</div></div>
    <div class="dates">${texts.map(t=>`<span>${t}</span>`).join('')}${D.calendar(month).map(d=>dayCell(d)).join('')}</div>`;
  $('#categories').innerHTML=`<div class="line"><h2>我的清单</h2>${iconBtn('plus','category','新建清单')}</div>
    <div class="cats">${[{id:'',name:'全部待办'},...state.categories].map(c=>`<div class="category ${cat===c.id?'active':''}">
    <button data-action="cat" data-value="${c.id}" aria-pressed="${cat===c.id}">${c.id?`<i class="dot" style="background:${D.colors[c.color]}"></i>`:svg('grid',16)}
    <span>${esc(c.name)}</span><small>${c.id?day.filter(t=>t.cat===c.id).length:total}</small></button>
    ${c.id?iconBtn('edit','category','编辑清单 '+c.name,c.id,'editcat'):''}</div>`).join('')}</div>`;
  const tasks=day.filter(t=>!cat||t.cat===cat);
  const active=D.order(tasks.filter(t=>!t.done),sort), completed=D.order(tasks.filter(t=>t.done),sort);
  const heading=cat?esc(state.categories.find(c=>c.id===cat).name):isToday?'今日待办':date+'待办';
  const modes={time:'按时间',priority:'重要优先',created:'最近添加'};
  const filters=[['all','全部',tasks.length],['open','未完成',active.length],['done','已完成',completed.length]];
  const empty = !tasks.length || (filter==='open'&&!active.length) || (filter==='done'&&!completed.length);
  $('#tasks').innerHTML=`<div class="line title"><h2>${heading}</h2>
    <button class="primary" data-action="new">${svg('plus')}新建待办</button></div>
    <div class="line filters"><div>${filters.map(([id,label,n])=>`<button data-action="filter" data-value="${id}" aria-pressed="${filter===id}">${label} <small>${n}</small></button>`).join('')}</div>
    <label class="sort" title="排序方式">${svg('sort',16)}<span>${modes[sort]}</span><select aria-label="排序方式" id="sort">${Object.keys(modes).map(v=>`<option ${sort===v?'selected':''} value="${v}">${modes[v]}</option>`).join('')}</select></label></div>
    <div class="rows">${empty?emptyState(tasks.length):`${filter!=='done'?active.map(taskRow).join(''):''}
    ${completed.length&&filter==='all'?`<button class="completed-title ${collapsed?'closed':''}" data-action="collapse" aria-expanded="${!collapsed}">${svg('down',15)}已完成 ${completed.length}</button>`:''}
    ${filter==='done'||(filter==='all'&&!collapsed)?completed.map(taskRow).join(''):''}`}</div>
    ${state.tasks.some(t=>t.sample)?'<div class="demo-notice">含示例日程 <button data-action="clear-sample">移除示例</button></div>':''}`;
  $('#summary').innerHTML=`<h2>${isToday?'今日':'当日'}统计</h2><div class="summary-body">
    <div class="ring"><svg viewBox="0 0 120 120" aria-hidden="true"><circle cx="60" cy="60" r="53" fill="none" stroke="#e3efea" stroke-width="12"/>
    <circle cx="60" cy="60" r="53" fill="none" stroke="#259774" stroke-width="12" pathLength="100" stroke-linecap="round" stroke-dasharray="${percent} 100" opacity="${percent?1:0}" transform="rotate(-90 60 60)"/></svg>
    <div><strong>${percent}<small>%</small></strong><span>完成率</span></div></div>
    <div class="legend"><div><i class="dot"></i>已完成<b>${done}</b></div><div><i class="dot dim"></i>未完成<b>${left}</b></div></div></div>
    <div class="total"><span>待办总数</span><b>${total} <small>项</small></b></div>`;
  const days=Array.from({length:7},(_,i)=>D.shift(selected,i-6));
  const series=days.map(d=>D.stats(byDay.get(d)||[]));
  const max=Math.max(1,...series.map(x=>x.total));
  const weekly=series.reduce((n,x)=>n+x.done,0);
  const weeklyTotal=series.reduce((n,x)=>n+x.total,0);
  $('#trend').innerHTML=`<div class="line"><h2>近七天</h2><small>${+days[0].slice(5,7)}/${+days[0].slice(8)} – ${+selected.slice(5,7)}/${+selected.slice(8)}</small></div>
    <div class="week-info">完成 <b>${weekly}</b> / ${weeklyTotal} 项</div>
    <div class="chart">${series.map(({total,done},i)=>`<button title="${short(days[i])} 完成 ${done} / ${total}" data-action="date" data-value="${days[i]}" aria-label="${days[i]} 完成 ${done} / ${total}"><span style="height:${Math.max(2,100*total/max)}%"><i style="height:${total?100*done/total:0}%"></i></span><small>${days[i]===today?'今':dayName(days[i])}</small></button>`).join('')}</div>
    <div class="chart-key"><i class="dot"></i>已完成<i class="dot dim"></i>未完成</div>`;
  $('#mobile').innerHTML=[['tasks','list','待办'],['left','calendar','月历'],['right','stats','统计']].map(([p,k,name])=>`<button data-action="page" data-value="${p}" aria-pressed="${p===page}">${svg(k,21)}${name}</button>`).join('');
  renderTools(day,byDay);syncReminders();
  if(desktop) {
    const {done,total}=D.stats(byDay.get(today)||[]);
    desktop.updateCounts({done,total});
  }
}
function taskRow(t) {
  const c=state.categories.find(c=>c.id===t.cat);
  const detail=t.time||t.notes||c||t.duration||t.remind||t.repeat;
  return `<article class="task ${t.done?'done':''}">
    <button class="toggle" data-action="toggle" data-value="${t.id}" role="checkbox" aria-checked="${t.done}" aria-label="${t.done?'取消完成':'标记完成'} ${esc(t.title)}"><span>${t.done?svg('check',14):''}</span></button>
    <button class="task-main" data-action="edit" data-value="${t.id}"><span>${esc(t.title)}</span>${detail?`<div class="meta">
    ${t.time?`<span>${svg('clock',14)}${t.time}</span>`:''}${c?`<small style="--tag:${D.colors[c.color]}">${esc(c.name)}</small>`:''}${t.duration?`<span>${t.duration} 分钟</span>`:''}${t.notes?svg('note',14):''}${t.repeat&&t.repeat!=='none'?svg('repeat',14):''}${t.remind?svg('bell',14):''}${clashes.has(t.id)?'<span class="collision">时间冲突</span>':''}</div>`:''}</button>
    ${t.subtasks?.length?`<button class="steps" data-action="steps" data-value="${t.id}" title="更新步骤进度">${svg('list',14)}${t.subtasks.filter(s=>s.done).length}/${t.subtasks.length}</button>`:''}
    ${iconBtn('star' ,'star',t.important?'取消重要标记':'标记为重要',t.id,'star '+(t.important?'on':''))}
  </article>`;
}
function emptyState(n) {
  return `<div class="empty"><div>${svg(n?'circle':'calendar',36)}</div><h3>${n?filter==='open'?'待办已全部完成':'还没有已完成的待办':cat?'这份清单当天没有待办':'这一天还没有安排'}</h3>
    ${n?'<button class="link" data-action="filter" data-value="all">查看全部</button>':
    `<button class="link" data-action="new">${svg('plus',16)}添加第一条待办</button>`}
    ${!state.tasks.length&&!cat&&!readOnly?'<button class="demo-btn" data-action="demo">体验示例日程</button>':''}</div>`;
}

function modal(title, body, onSubmit) {
  dialog.innerHTML=`<form><div class="line"><h2 id="dialogTitle">${title}</h2>${iconBtn('close','close','关闭')}</div>${body}<p id="error" role="alert" hidden></p></form>`;
  dialog.querySelector('form').onsubmit=e=>{ e.preventDefault(); if(onSubmit)onSubmit(new FormData(e.target)); };
  if(!dialog.open) dialog.showModal();
  const focus=dialog.querySelector('[autofocus]')||dialog.querySelector('.primary')||dialog.querySelector('button');
  focus?.focus();
}
function error(message) {
  $('#error').hidden=false; $('#error').textContent=message;
}
const footer=(ok='保存',before='',danger=false)=>`<div class="bottom">${before}
  <button type="button" class="secondary" data-action="close">取消</button>
  <button type="submit" class="primary ${danger?'danger':''}">${ok}</button></div>`;
function confirmAction(title,desc,ok,fn) {
  modal(title,`<p class="description">${esc(desc)}</p>${footer(ok,'',true)}`,()=>{dialog.close();fn();});
  dialog.querySelector('.secondary').focus();
}
function editTask(task,dateOverride) {
  const t=task||{date:dateOverride||selected,title:'',time:'',notes:'',cat,important:false,done:false};
  const repeat=t.repeat||'none';
  const leads=[[0,'准时'],[5,'提前 5 分钟'],[10,'提前 10 分钟'],[15,'提前 15 分钟'],[30,'提前 30 分钟'],[60,'提前 1 小时'],[1440,'提前 1 天']];
  modal(task?'编辑待办':'新建待办',`
    <label>待办事项<input name="title" required maxlength="150" placeholder="准备做什么？" autocomplete="off" autofocus value="${esc(t.title)}"></label>
    <div class="form-pair"><label>日期<input type="date" required name="date" min="1000-01-01" max="9999-12-31" value="${t.date}"></label>
      <label>时间 <small>选填</small><input type="time" name="time" value="${t.time}"></label></div>
    <div class="form-pair"><label>预计时长（分钟）<input type="number" required name="duration" min="1" max="1440" value="${t.duration||30}"></label>
      <label>清单<select name="cat"><option value="">无分类</option>${state.categories.map(c=>`<option value="${c.id}" ${t.cat===c.id?'selected':''}>${esc(c.name)}</option>`).join('')}</select></label></div>
    <p class="collision" id="overlap" hidden></p>
    <div class="form-pair"><label>重复<select name="repeat">${Object.entries(P.repeats).map(([id,label])=>`<option value="${id}" ${id===repeat?'selected':''}>${label}</option>`).join('')}</select></label>
      <label>提醒<select name="lead"><option value="">不提醒</option>${leads.map(([n,label])=>`<option value="${n}" ${t.remind&&n===(t.lead||0)?'selected':''}>${label}</option>`).join('')}</select></label></div>
    <p id="frequency" hidden>勾选完成后自动生成下一次，子任务进度归零。</p>
    <p id="notifyNote" hidden>${desktop?'请保持应用在托盘或菜单栏运行，并允许系统通知。':window.zakAndroid?'Android 省电模式可能会延迟提醒。':'网页需要保持打开，后台休眠时提醒可能延迟。'}</p>
    <label class="important"><input type="checkbox" name="important" ${t.important?'checked':''}>标记为重要</label>
    <details class="more" ${t.subtasks?.length||t.notes?'open':''}><summary>子任务与备注${t.subtasks?.length?` · ${t.subtasks.length} 个步骤`:''}</summary>
      <label>子任务 <small>每行一步，最多 100 步</small><textarea name="steps" rows="3" placeholder="查资料&#10;写提纲">${esc((t.subtasks||[]).map(s=>s.title).join('\n'))}</textarea></label>
      <label>备注<textarea name="notes" rows="2" maxlength="2000" placeholder="添加补充信息">${esc(t.notes)}</textarea></label>
    </details>
    ${footer(task?'保存':'添加待办',task?iconBtn('trash','delete','删除待办',t.id,'remove')+`<button class="link duplicate" type="button" data-action="duplicate" data-value="${t.id}" title="按原记录复制，关闭提醒和重复">复制到次日</button>`:'')}`,fd=>{
      const title=fd.get('title').trim(),date=fd.get('date'),time=fd.get('time'),lead=fd.get('lead'),r=fd.get('repeat');
      if(!title)return error('请填写待办事项');
      if(!D.validDate(date))return error('请选择有效日期');
      if(lead!==''&&!time)return error('如需提醒，请先填写时间');
      if(lead!==''&&!t.done&&(!t.remind||date!==t.date||time!==t.time||+lead!==(t.lead||0))&&new Date(date+'T'+time).getTime()-Number(lead)*60000<=Date.now())return error('提醒时刻已过，请更换日期、时间或关闭提醒');
      const previous=[...(t.subtasks||[])];
      const steps=fd.get('steps').split(/\r?\n/).map(s=>s.trim()).filter(Boolean);
      if(steps.length>100||steps.some(s=>s.length>150))return error('最多 100 个步骤，每行最多 150 字');
      const subtasks=steps.map(title=>{
        const i=previous.findIndex(s=>s.title===title);
        return {title,done:i>-1?previous.splice(i,1)[0].done:false};
      });
      const entry={id:t.id||D.id(),title,date,time,cat:fd.get('cat'),notes:fd.get('notes').trim(),important:fd.has('important'),
        done:t.done,repeat:r,duration:Number(fd.get('duration')),subtasks,remind:lead!=='',lead:Number(lead)};
      if(t.nextId)entry.nextId=t.nextId;
      if(t.anchor&&date===t.date&&r===repeat)entry.anchor=t.anchor;
      if(entry.remind&&!t.remind)requestReminders();
      if(task)state.tasks=state.tasks.map(item=>item.id===t.id?entry:item);
      else state.tasks.unshift(entry);
      if(cat&&cat!==entry.cat)cat='';
      dialog.close();go(date);persist();toast(task?'已保存修改':'已添加待办');
    });
  const form=dialog.querySelector('form');
  const update=()=>{
    const fd=new FormData(form);
    $('#frequency').hidden=fd.get('repeat')==='none';
    $('#notifyNote').hidden=fd.get('lead')==='';
    const test={id:t.id||'new',date:fd.get('date'),time:fd.get('time'),duration:+fd.get('duration'),done:t.done};
    const conflicts=state.tasks.filter(x=>x!==t&&x.time&&test.time&&!x.done&&P.conflicts([x,test]).size);
    $('#overlap').hidden=!conflicts.length;
    $('#overlap').textContent=conflicts.length?`与「${conflicts[0].title}」${conflicts.length>1?'等 '+conflicts.length+' 项':''}时间重叠，仍可保存。`:'';
  };
  form.addEventListener('change',update);update();
}
function editCategory(c) {
  const current=c?c.color:state.categories.length%D.colors.length;
  modal(c?'编辑清单':'新建清单',`<label>清单名称<input name="name" required autofocus maxlength="16" placeholder="例如，旅行" value="${esc(c?.name||'')}"></label>
    <fieldset><legend>标签颜色</legend>
    ${D.colors.map((color,i)=>`<input type="radio" name="color" value="${i}" aria-label="${['蓝','橙','紫','绿','粉','灰蓝','黄','红'][i]}色" style="background:${color}" ${i===current?'checked':''}>`).join('')}</fieldset>
    ${footer('保存',c?iconBtn('trash','delete-category','删除清单',c.id,'remove'):'')}`,fd=>{
      const name=fd.get('name').trim();
      if(!name||state.categories.some(v=>v.name===name&&v!==c))return error('请填写不重复的清单名称');
      const color=Number(fd.get('color'));
      if(c)Object.assign(c,{name,color});
      else state.categories.push({id:D.id(),name,color});
      dialog.close();persist();
    });
}
function search() {
  modal('搜索所有日期',`<input aria-label="搜索内容" type="search" placeholder="输入待办、备注或清单名称" autofocus autocomplete="off"><div id="results"></div>`);
  const input=dialog.querySelector('input');
  input.oninput=()=>{
    const q=input.value.trim().toLowerCase();
    const matches=state.tasks.filter(t=>[t.title,t.notes,...(t.subtasks||[]).map(s=>s.title),state.categories.find(c=>c.id===t.cat)?.name||''].some(s=>s.toLowerCase().includes(q)))
      .sort((a,b)=>Number(b.date===today)-Number(a.date===today)||b.date.localeCompare(a.date));
    const results=$('#results');
    results.innerHTML=matches.length?`<p>${q?'找到':'共'} ${matches.length} 项</p>`:'<p>没有找到待办</p>';
    let index=0;
    function more() {
      const rows=matches.slice(index,index+50);
      results.insertAdjacentHTML('beforeend',rows.map(t=>`<button type="button" data-action="locate" data-value="${t.id}"><span>${esc(t.title)}</span><small>${t.date}　${t.done?'已完成':'未完成'}</small></button>`).join(''));
      index+=rows.length;
      if(index<matches.length) {
        const btn=document.createElement('button');btn.type='button';btn.textContent='显示更多';
        btn.onclick=()=>{ btn.remove();more(); };
        results.append(btn);
      }
    }
    more();
  };
  input.oninput();
}
async function settings() {
  const opts=desktop?await desktop.getSettings():null;
  modal('设置',`${opts?`<h3>桌面快捷操作</h3>
    <div class="setting-row"><span>显示或隐藏窗口</span><kbd>${esc(opts.shortcut)}</kbd></div>
    ${opts.captureShortcut?`<div class="setting-row"><span>快速添加</span><kbd>${esc(opts.captureShortcut)}</kbd></div>${opts.captureRegistered?'':'<p>快速添加快捷键注册失败，仍可点击 AI 助手。</p>'}`:''}
    ${opts.registered?'':'<p class="danger-text">快捷键已被占用，可使用悬浮球或托盘图标。</p>'}
    <label class="setting-row">显示悬浮球<input id="ball" type="checkbox" ${opts.ball?'checked':''}></label>
    <p>关闭主窗口后继续在后台运行。右键单击悬浮球或托盘图标可退出。</p>`:''}
    <h3>AI 助手</h3><p>本地识别、排程与复盘无需联网。在线 AI 只在你主动使用时发送相关内容。密钥仅保留在当前会话中。</p>
    <button class="link" type="button" data-action="ai" data-value="settings">配置模型服务</button>
    <h3>数据与备份</h3><p>JSON 备份包含清单、待办和最近删除的事项，不含专注历史与模型密钥。换设备或卸载应用前，请先导出 JSON 文件，在另一台设备上导入。</p>
    <div class="data-actions"><button class="secondary" type="button" data-action="export">${svg('download')}导出备份</button><button class="secondary" type="button" data-action="import">${svg('upload')}导入备份</button></div>
    ${state.tasks.some(t=>t.sample)?'<button type="button" class="link" data-action="clear-sample">移除示例日程</button>':''}
    <button class="link" type="button" data-action="calendar-export">${svg('calendar',16)}导出未完成日程（.ics）</button>
    <div class="setting-row"><button class="link" type="button" data-action="trash">最近删除（${state.trash?.length||0}）</button></div>
    <h3>快捷键</h3>
    <div class="setting-row">AI 助手 / 周计划 / 专注<kbd>A / W / F</kbd></div>
    <div class="setting-row">新建待办<kbd>N</kbd></div><div class="setting-row">搜索待办<kbd>${mac?'⌘':'Ctrl'} + K</kbd></div>
    <div class="setting-row">回到今天<kbd>T</kbd></div><div class="setting-row">前一天 / 后一天<kbd>← / →</kbd></div>
    <p class="version">Zak Daily　v1.1.0</p>`);
  if(opts) $('#ball').onchange=async(e)=>{
    const box=e.target;
    try { box.checked=(await desktop.setBall(box.checked)).ball; }
    catch {box.checked=!box.checked;error('无法更改悬浮球设置');}
  };
}
desktop?.onSettingsChange?.(opts=>{if($('#ball')) $('#ball').checked=opts.ball;});
function exportData() {
  const str=readOnly?localStorage.getItem(key):JSON.stringify(state,null,2);
  const filename='zak-daily-'+today+'.json';
  if(window.zakAndroid?.exportJson) return window.zakAndroid.exportJson(filename,str);
  const url=URL.createObjectURL(new Blob([str],{type:'application/json'}));
  const link=document.createElement('a');
  link.href=url;link.download=filename;document.body.append(link);link.click();link.remove();
  setTimeout(()=>URL.revokeObjectURL(url),30000);
}
$('#upload').onchange=async e=>{
  const file=e.target.files[0];e.target.value='';
  if(!file)return;
  let backup;
  try {backup=D.validate(JSON.parse(await file.text()));}
  catch { if(!dialog.open)await settings();error('无法读取此备份，请选择有效的 Zak Daily JSON 文件。');return;}
  confirmAction('导入备份',`将用备份中的 ${backup.tasks.length} 条待办和 ${backup.categories.length} 份清单替换本机数据。当前数据会被覆盖，请先确认已导出备份。`,'替换并导入',()=>{
    try {localStorage.setItem(key,JSON.stringify(backup));}
    catch {toast('存储空间不足，导入已取消');return;}
    readOnly=false;state=backup;cat='';$('#warning').hidden=true;go(today);toast('备份已导入');
  });
};
function handle(action,val) {
  const t=state.tasks.find(t=>t.id===val), c=state.categories.find(c=>c.id===val);
  if(readOnly&&['new','day-new','edit','star','toggle','category','demo','steps','overdue','ai'].includes(action))return settings();
  switch(action) {
    case 'weekly':showBoard=!showBoard;render();window.scrollTo(0,0);return;
    case 'step-week':case 'week-today':{
      const date=action==='week-today'?today:D.shift(selected,Number(val));
      if(D.validDate(date)){selected=date;month=D.monthStart(date);render();}return;
    }
    case 'calendar-export':return exportCalendar();
    case 'ai':return ai(val);
    case 'focus':return window.ZakFocus.open();
    case 'overdue':return overdue();
    case 'trash':return trash();
    case 'restore':return restore(+val);
    case 'empty-trash':return confirmAction('清空最近删除','清空后无法还原这些待办，确认继续吗？','永久清空',()=>{state.trash=[];persist();toast('已清空最近删除');});
    case 'duplicate':{
      if(!t)return;
      const date=D.shift(t.date,1);
      if(!D.validDate(date))return error('日期超出允许范围');
      const copy={...t,id:D.id(),date,done:false,remind:false,lead:0,repeat:'none',subtasks:(t.subtasks||[]).map(s=>({...s,done:false}))};
      delete copy.nextId;delete copy.anchor;delete copy.sample;
      const original=copyState();
      state.tasks.unshift(copy);dialog.close();cat='';go(date);resetWithUndo(original,'已复制到 '+short(date));return;
    }
    case 'steps':return subtasks(t);
    case 'day-new':return editTask(null,val);
    case 'conflicts':return listConflicts();
    case 'today': cat='';return go(today);
    case 'date':return go(val);
    case 'month':{
      const target=D.nextMonth(month,Number(val));
      if(D.validDate(target))month=target;
      return render();
    }
    case 'page':return navigate(val);
    case 'cat':cat=val;filter='all';collapsed=false;return navigate('tasks');
    case 'filter':filter=val;collapsed=false;return render();
    case 'collapse':collapsed=!collapsed;return render();
    case 'toggle':case 'star':
      if(!t)return;
      if(action==='toggle')toggleTask(t);else {t.important=!t.important;persist();}
      document.querySelector(`[data-action="${action}"][data-value="${val}"]`)?.focus({preventScroll:true});
      return;
    case 'new':return editTask();
    case 'edit':if(t)editTask(t);return;
    case 'delete': {
      if(!t)return;
      state.tasks.splice(state.tasks.indexOf(t),1);
      dialog.close();
      if(t.sample){persist();return toast('已删除示例',()=>{if(!state.categories.some(c=>c.id===t.cat))t.cat='';state.tasks.unshift(t);persist();});}
      state.trash=[{task:t,deletedAt:Date.now()},...(state.trash||[])].slice(0,500);
      persist();
      return toast('已移到最近删除',()=>restore(state.trash?.findIndex(row=>row.task.id===t.id)));
    }
    case 'undo':$('#toast').hidden=true;undo?.();undo=null;return;
    case 'category':return editCategory(c);
    case 'delete-category':return confirmAction('删除清单',`删除「${c.name}」后，其中的待办将保留在全部待办中。`,'删除清单',()=>{
      state.categories=state.categories.filter(x=>x!==c);
      [...state.tasks,...(state.trash||[]).map(row=>row.task)].forEach(item=>{if(item.cat===val)item.cat='';});persist();
    });
    case 'close':return dialog.close();
    case 'settings':return settings();
    case 'search':return search();
    case 'locate':
      if(!t)return;
      dialog.close();cat='';go(t.date);
      const row=document.querySelector(`[data-action="edit"][data-value="${val}"]`);
      row?.focus();row?.scrollIntoView({block:'center'});row?.closest('.task').classList.add('found');return;
    case 'export':return exportData();
    case 'import':return $('#upload').click();
    case 'demo': {
      if(state.tasks.length)return;
      const demo=D.demo(today);
      state.tasks=demo.tasks.map(t=>({...t,cat:state.categories.find(c=>c.name===demo.categories.find(d=>d.id===t.cat)?.name)?.id||''}));
      cat='';go(today);persist();return;
    }
    case 'clear-sample':
      if(dialog.open)dialog.close();
      const removed=state.tasks.filter(t=>t.sample);
      state.tasks=state.tasks.filter(t=>!t.sample);persist();
      return toast('已移除示例日程',()=>{state.tasks.push(...removed.map(t=>({...t,cat:state.categories.some(c=>c.id===t.cat)?t.cat:''})));persist();});
  }
}
document.addEventListener('click',e=>{
  const btn=e.target.closest('button[data-action]');
  if(btn&&!btn.closest('#aiDialog,#focusDialog,#focusMini'))handle(btn.dataset.action,btn.dataset.value);
});
document.addEventListener('change',e=>{ if(e.target.id==='sort'){sort=e.target.value;render();} });
dialog.addEventListener('click',e=>{
  if(e.target===dialog){
    const r=dialog.getBoundingClientRect();
    if(e.clientX<r.left||e.clientX>r.right||e.clientY<r.top||e.clientY>r.bottom)dialog.close();
  }
});
document.addEventListener('keydown',e=>{
  if(inDialog()||e.isComposing||e.altKey||e.target.matches('select,input,textarea'))return;
  const k=e.key.toLowerCase();
  if(e.metaKey||e.ctrlKey){if(k==='k'){e.preventDefault(); search();}return;}
  if(k==='a'){e.preventDefault();handle('ai','capture');}
  if(k==='w')handle('weekly');
  if(k==='f')handle('focus');
  if(k==='n'){e.preventDefault();handle('new');}
  if(k==='t')handle('today');
  if(k==='arrowleft'||k==='arrowright'){e.preventDefault();go(D.shift(selected,k==='arrowright'?1:-1));}
});
window.zakHandleBack=()=>{
  if($('#aiDialog')?.open){window.ZakAI.close();return true;}
  if($('#focusDialog')?.open){$('#focusDialog').close();return true;}
  if(dialog.open){dialog.close();return true;}
  if(showBoard){showBoard=false;render();return true;}
  if(page!=='tasks'){navigate('tasks');return true;}
  if(cat||filter!=='all'){cat='';filter='all';render();return true;}
  return false;
};
function checkDay() {
  const now=todayKey();
  if(now===today)return;
  if(state.trash)state.trash=state.trash.filter(row=>Date.now()-row.deletedAt<30*86400000);
  if(selected===today&&!inDialog()){selected=now;month=D.monthStart(now);}
  today=now;render();
}
window.addEventListener('storage',e=>{
  if(e.key!==key)return;
  if($('#aiDialog')?.open)window.ZakAI.close();
  if(dialog.open){dialog.close();toast('其他窗口已更新日程，请重新打开编辑');}
  undo=null;readOnly=false;state=read();render();
});
const P=window.ZakPlanner;
const fmtMinutes=n=>n>=60?`${Math.floor(n/60)} 小时${n%60?' '+(n%60)+' 分钟':''}`:n+' 分钟';
let showBoard=false,clashes=new Set(),reminderSignature='',lastChecked=Date.now();
const inDialog=()=>!!document.querySelector('dialog[open]');
const copyState=()=>JSON.parse(JSON.stringify(state));
const resetWithUndo=(snapshot,msg)=>{
  persist();
  const applied=JSON.stringify(state);
  toast(msg,()=>{
    if(JSON.stringify(state)!==applied)return toast('待办已变化，已保留新内容');
    state=snapshot;persist();toast('已撤销');
  });
};
function toggleTask(t){
  if(!t||readOnly)return;
  const next=P.toggle(state,t);
  persist();
  if(next)toast(`已安排下次 · ${short(next.date)}`);
}
function relocate(id,date){
  const t=state.tasks.find(item=>item.id===id);
  if(readOnly||!t||!D.validDate(date)||t.date===date)return;
  const before=copyState();
  t.date=date;delete t.anchor;
  resetWithUndo(before,`已移至 ${short(date)}${P.conflicts(state.tasks).has(id)?'，请留意时间冲突':''}`);
}
function ai(mode='capture'){
  if(readOnly)return settings();
  if(dialog.open)dialog.close();
  window.ZakAI.open({mode,today,selected,state:{tasks:state.tasks,categories:state.categories},apply:plan=>{
    let updated;
    try{updated=P.applyPlan(state,plan);}catch(e){window.alert(e.message);return false;}
    const original=copyState();
    state=updated;
    const n=plan.create?.length||0,m=plan.reschedule?.length||0;
    const first=plan.create?.[0]?.date||selected;
    cat='';go(first);
    resetWithUndo(original,`${n?`已添加 ${n} 项待办`:''}${m?`已安排 ${m} 项待办`:''}`);
    return true;
  }});
}
function overdue(){
  const backlog=state.tasks.filter(t=>!t.done&&t.date<today).sort((a,b)=>a.date.localeCompare(b.date));
  if(!backlog.length)return toast('没有逾期的待办');
  modal('处理逾期待办',`<p>选择需要继续的事项。顺延会保留时长和子任务，清空原来的时间和提醒，方便重新排程。</p>
    <div class="line"><button type="button" class="link" id="selectAll">全选</button><span>共 ${backlog.length} 项</span></div>
    <div class="backlog">${backlog.map(t=>`<label><input type="checkbox" name="pick" value="${t.id}"><span>${esc(t.title)}<small>${t.date}　${t.time}</small></span></label>`).join('')}</div>
    <label>移到<input required type="date" name="date" min="${today}" max="9999-12-31" value="${today}"></label>
    ${footer('顺延所选')}`,fd=>{
      const picks=new Set(fd.getAll('pick')),date=fd.get('date');
      if(!picks.size)return error('请先选择至少一项');
      if(!D.validDate(date)||date<today)return error('请选择今天或以后的日期');
      const snapshot=copyState();
      backlog.filter(t=>picks.has(t.id)).forEach(t=>{t.date=date;t.time='';t.remind=false;t.lead=0;delete t.anchor;});
      dialog.close();cat='';go(date);resetWithUndo(snapshot,`已顺延 ${picks.size} 项，点击「智能排程」安排时间`);
    });
  $('#selectAll').onclick=e=>{
    const boxes=[...dialog.querySelectorAll('[name=pick]')], checked=!boxes.every(b=>b.checked);
    boxes.forEach(b=>b.checked=checked);e.target.textContent=checked?'取消全选':'全选';
  };
}
function renderTools(day,byDay){
  const pending=state.tasks.filter(t=>!t.done&&t.date<today).length;
  const tools=$('#tools');
  tools.innerHTML=`<button data-action="weekly" aria-pressed="${showBoard}" title="日程与周计划切换">${svg('calendar')}<span>${showBoard?'日程':'周计划'}</span></button>
    <button class="magic" data-action="ai" data-value="capture">${svg('spark')}AI 助手</button>`;
  const left=day.filter(t=>!t.done),n=left.filter(t=>clashes.has(t.id)).length;
  const total=left.reduce((sum,t)=>sum+(t.duration||30),0);
  const insight=`<div class="workflow"><button data-action="ai" data-value="plan" title="按时长和空档安排未定时待办">${svg('spark',16)}智能排程</button>
    <button data-action="ai" data-value="review">${svg('stats',15)}每日复盘</button>
    <button data-action="focus">${svg('timer',16)}专注</button></div>
    ${pending?`<button class="past" data-action="overdue">${svg('clock',15)}有 ${pending} 项逾期待办<span>批量处理 ${svg('right',14)}</span></button>`:''}`;
  $('#tasks .title').insertAdjacentHTML('afterend',insight);
  $('#summary').insertAdjacentHTML('beforeend',`<div class="workload">剩余预计用时<b>${fmtMinutes(total)}</b></div>${n?`<button class="link collision" data-action="conflicts">${n} 项时间冲突 · 查看</button>`:''}`);
  document.body.classList.toggle('board-open',showBoard);
  const board=$('#board');
  board.hidden=!showBoard;
  if(!showBoard){board.innerHTML='';return;}
  const monday=D.monday(selected),sunday=D.shift(monday,6);
  const days=Array.from({length:7},(_,i)=>D.shift(monday,i));
  const week=days.flatMap(d=>byDay.get(d)||[]);
  const stats=D.stats(week);
  board.innerHTML=`<div class="line board-header"><h2>周计划</h2>
    <div class="arrows">${iconBtn('left','step-week','上一周','-7')}<button class="now" data-action="week-today">本周</button>${iconBtn('right','step-week','下一周','7')}</div>
    <button class="secondary" data-action="weekly">返回日程</button></div>
    <div class="week-data">${short(monday)} – ${short(sunday)}　已完成 ${stats.done} / ${stats.total} 项　剩余约 ${fmtMinutes(week.filter(t=>!t.done).reduce((n,t)=>n+(t.duration||30),0))}</div>
    <div class="columns">${days.map(date=>{
      const items=D.order(byDay.get(date)||[],sort);
      return `<div class="column ${today===date?'current':''}" data-drop="${date}">
        <button data-action="date" data-value="${date}">${date===today?'今天':'周'+dayName(date)} <span>${date.slice(5).replace('-','/')}</span></button>
        ${items.map(t=>`<button class="tile ${t.done?'finished':''}" draggable="true" data-action="edit" data-value="${t.id}">
          <small>${t.done?'✓ ':t.important?'★ ':''}${t.time||'待安排'} · ${t.duration||30} 分</small><span>${esc(t.title)}</span>
          ${clashes.has(t.id)?'<small class="collision">时间冲突</small>':''}</button>`).join('')}
        <button class="quick" data-action="day-new" data-value="${date}">${svg('plus',16)}添加</button>
      </div>`;
    }).join('')}</div>
    <p>点击日期打开当天清单。可在电脑上拖动待办调整日期，或点开待办修改时间。</p>`;
}
let dragged='';
$('#board').addEventListener('dragstart',e=>{
  const tile=e.target.closest('.tile');if(!tile)return;
  dragged=tile.dataset.value;e.dataTransfer.setData('text/plain',dragged);e.dataTransfer.effectAllowed='move';
});
function resetDrag(){document.querySelectorAll('.column.target').forEach(c=>c.classList.remove('target'));}
$('#board').addEventListener('dragover',e=>{
  const col=e.target.closest('.column');
  if(!dragged||!col)return;
  e.preventDefault();resetDrag();col.classList.add('target');
});
$('#board').addEventListener('dragend',()=>{resetDrag();dragged='';});
$('#board').addEventListener('drop',e=>{
  e.preventDefault();
  const col=e.target.closest('.column');
  if(dragged&&col)relocate(dragged,col.dataset.drop);
  resetDrag();dragged='';
});
function trash(){
  const items=state.trash||[];
  modal('最近删除',`<p>保留最近 30 天删除的待办，最多 500 项。还原时会保留日期、步骤和备注。</p>
    <div class="trash-items">${items.map(({task,deletedAt},i)=>`<div><span>${esc(task.title)}<small>原日期 ${task.date} · ${D.format(new Date(deletedAt))} 删除</small></span>
      <button type="button" data-action="restore" data-value="${i}" class="link">还原</button></div>`).join('')||'<p>最近没有删除的待办。</p>'}</div>
    ${items.length?'<button class="secondary danger-text" type="button" data-action="empty-trash">清空最近删除</button>':''}`);
}
function restore(i){
  const item=state.trash?.[i];
  if(!item)return;
  state.trash.splice(i,1);
  const t=item.task;
  if(!state.categories.some(c=>c.id===t.cat))t.cat='';
  if(state.tasks.some(x=>x.id===t.id))t.id=D.id();
  state.tasks.unshift(t);
  dialog.close();cat='';go(t.date);persist();toast('已还原到 '+short(t.date));
}

function listConflicts(){
  const items=state.tasks.filter(t=>clashes.has(t.id)&&t.date===selected);
  modal('时间冲突',`<p>以下事项与其他安排重叠，点击标题可以调整时间或时长。</p><div id="results">${D.order(items,'time').map(t=>`<button type="button" data-action="edit" data-value="${t.id}">${esc(t.title)}<small>${t.time} · ${fmtMinutes(t.duration||30)}</small></button>`).join('')}</div>`);
}
function subtasks(t){
  if(!t?.subtasks?.length)return;
  modal('完成步骤',`<h3 class="overflow-text">${esc(t.title)}</h3><div class="backlog">
    ${t.subtasks.map((s,i)=>`<label><input type="checkbox" name="step" value="${i}" ${s.done?'checked':''}><span>${esc(s.title)}</span></label>`).join('')}</div>
    ${!t.done?'<label class="setting-row">同时完成这条待办<input type="checkbox" name="finish"></label>':''}
    ${footer('保存进度')}`,fd=>{
      const done=new Set(fd.getAll('step'));
      t.subtasks.forEach((s,i)=>s.done=done.has(String(i)));
      dialog.close();if(!t.done&&fd.has('finish'))toggleTask(t);else persist();
    });
}
function exportCalendar(){
  const tasks=state.tasks.filter(t=>!t.done);
  if(!tasks.length)return error('没有未完成的待办可导出');
  const content=P.ics(tasks),filename='zak-daily-'+today+'.ics';
  if(window.zakAndroid?.exportIcs)return window.zakAndroid.exportIcs(filename,content);
  const link=document.createElement('a');
  link.href=URL.createObjectURL(new Blob([content],{type:'text/calendar;charset=utf-8'}));
  link.download=filename;document.body.append(link);link.click();link.remove();setTimeout(()=>URL.revokeObjectURL(link.href),30000);
}
async function requestReminders(){
  if(window.zakAndroid?.requestReminders){window.zakAndroid.requestReminders();return;}
  if(desktop?.requestReminders){
    if(!(await desktop.requestReminders()))warn('系统暂不支持通知，仍会保存日程。');
    return;
  }
  try{
    const allowed='Notification' in window&&await Notification.requestPermission()==='granted';
    if(!allowed)warn('未获得系统通知权限。网页版仅在页面运行时提供站内提醒。');
  }catch{warn('当前浏览器无法发出系统通知，仍可使用站内提醒。');}
}
window.zakRemindersResult=allowed=>{if(!allowed)warn('请在系统设置中允许 Zak Daily 发送通知。');};
function syncReminders(){
  const list=P.reminders(state.tasks),signature=JSON.stringify(list);
  if(signature===reminderSignature||readOnly)return;
  reminderSignature=signature;
  try{
    if(desktop?.setReminders)desktop.setReminders(list).catch(()=>{reminderSignature='';warn('提醒计划未能更新，请检查系统通知设置。');});
    else if(window.zakAndroid?.setReminders)window.zakAndroid.setReminders(signature);
  }catch{reminderSignature='';warn('无法更新提醒计划，请检查系统权限。');}
}
function browserTick(){
  const now=Date.now(),from=lastChecked;lastChecked=now;
  if(desktop||window.zakAndroid||readOnly)return;
  const due=P.reminders(state.tasks,now).filter(t=>t.at>from&&t.at<=now);
  for(const item of due){
    toast('提醒 · '+item.title);
    if('Notification' in window&&Notification.permission==='granted'){
      try{const n=new Notification('Zak Daily',{body:item.title,tag:item.id});n.onclick=()=>{window.focus();handle('locate',item.id);};}catch{/* Keep in-page reminder. */}
    }
  }
}
function startIntegrations(){
  window.ZakFocus?.init({getState:()=>state,getSelected:()=>selected,onComplete:id=>{
    const task=state.tasks.find(t=>t.id===id);
    if(!task||task.done||readOnly)return false;
    toggleTask(task);return true;
  }});
  desktop?.onReminderClick?.(id=>{if(!inDialog())handle('locate',id);});
  desktop?.onCapture?.(()=>{if(!inDialog())ai();});
  setInterval(browserTick,10000);
  window.addEventListener('focus',browserTick);
}

startIntegrations();
window.addEventListener('focus',checkDay);
setInterval(checkDay,30000);
render();
if(document.querySelector('link[rel=manifest]')&&!window.zakAndroid&&location.protocol!=='file:'&&'serviceWorker' in navigator) {
  navigator.serviceWorker.register('./sw.js').catch(()=>warn('离线资源未能缓存。重新联网后请刷新页面。'));
}
})();
