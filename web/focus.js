/* The timer stores a deadline when running, and a duration when paused. */
(() => {
  'use strict';
  const D = window.Daily, key = 'zak.daily.focus.v1';
  const blank = () => ({work:25, rest:5, sound:false, session:null, history:[]});
  const today = () => D.format(new Date());
  const validMinutes = (n, max) => Number.isInteger(n) && n > 0 && n <= max;
  const validTime = t => Number.isSafeInteger(t) && t >= 0 && t < 8640000000000000;
  const clock = ms => {
    const seconds = Math.ceil(ms / 1000);
    return D.pad(Math.floor(seconds / 60)) + ':' + D.pad(seconds % 60);
  };
  const remaining = s => s.deadline ? Math.max(0, Math.min(s.total, s.deadline - Date.now())) : s.left;
  const options = {};
  let data, dialog, mini, notice, timeout, audio, stopping = false, dateShown;
  const $ = id => document.getElementById('focus' + id);
  const tasks = () => (options.getState?.() || options.state)?.tasks || [];
  const selected = () => options.getSelected?.() || options.selected || today();

  function read() {
    try {
      const value = JSON.parse(localStorage.getItem(key));
      if (!value) return blank();
      const {work,rest,sound,session:s,history} = value;
      if (!validMinutes(work,180) || !validMinutes(rest,60) || !Array.isArray(history)) throw Error();
      if (s && (!['work','rest'].includes(s.mode) || s.total !== value[s.mode]*60000 ||
          !validTime(s.deadline) || !validTime(s.left) || s.left > s.total || typeof s.title !== 'string')) throw Error();
      return {work,rest,sound:!!sound,session:s,history:history.filter(h =>
        h && validTime(h.end) && validMinutes(h.minutes,180) && typeof h.title === 'string')};
    } catch {
      $('Warning').hidden = false;
      return data || blank();
    }
  }
  function save() {
    try { localStorage.setItem(key,JSON.stringify(data)); $('Warning').hidden = true; }
    catch { $('Warning').hidden = false; }
  }

  function enableSound() {
    if (!data.sound) return;
    try {
      if (!audio) audio = new (window.AudioContext || window.webkitAudioContext)();
      if (audio.state === 'suspended') audio.resume().catch(() => {});
    } catch { data.sound = $('Sound').checked = false; $('AudioWarning').hidden = false; }
  }
  function ring() {
    if (!data.sound || !audio || audio.state !== 'running') return;
    [523,659,784].forEach((f,i) => {
      const osc = audio.createOscillator(), gain = audio.createGain(), at = audio.currentTime + .17*i;
      osc.frequency.value = f;
      gain.gain.setValueAtTime(0,at);
      gain.gain.linearRampToValueAtTime(.11,at+.03);
      gain.gain.exponentialRampToValueAtTime(.0001,at+1);
      osc.connect(gain).connect(audio.destination);
      osc.start(at); osc.stop(at+1);
    });
  }

  function mount() {
    dialog = document.createElement('dialog');
    dialog.id = 'focusDialog';
    dialog.setAttribute('aria-labelledby','focusTitle');
    dialog.innerHTML = `
      <div class="zf-heading">
        <h2 id="focusTitle">番茄专注</h2>
        <label title="在应用打开时播放结束提示音"><input id="focusSound" type="checkbox">结束提示音</label>
        <button id="focusClose" class="icon-btn" aria-label="关闭">
          <svg viewBox="0 0 24 24" width="20" height="20" aria-hidden="true"><path d="M6 6l12 12M6 18 18 6" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/></svg>
        </button>
      </div>
      <p id="focusWarning" role="alert" hidden>无法读写本机专注记录，关闭页面后可能丢失进度。</p>
      <p id="focusAudioWarning" role="alert" hidden>此设备暂不支持提示音。</p>
      <div class="zf-dial">
        <svg viewBox="0 0 220 220" aria-hidden="true">
          <defs>
            <clipPath id="focusClip"><circle cx="110" cy="110" r="96"/></clipPath>
            <linearGradient id="focusSky" x2="0" y2="1"><stop stop-color="#e2f6f3"/><stop offset=".62" stop-color="#fffde9"/></linearGradient>
          </defs>
          <g clip-path="url(#focusClip)">
            <path fill="url(#focusSky)" d="M0 0h220v220H0z"/>
            <circle cx="122" cy="161" r="17" fill="#ffce7a"/>
            <path d="M12 128Q42 123 80 151T173 150T221 132V220H0Z" fill="#b1ddd1"/>
            <path d="M0 169Q48 165 96 157T159 143T221 142V220H0Z" fill="#87caba"/>
            <path d="M0 135Q46 142 89 170T218 152V220H0Z" fill="#55ad90"/>
            <path d="M0 189Q58 195 113 183T220 170V220H0Z" fill="#2d856c"/>
            <path d="M53 143l-8 19h4l-7 14h22l-7-14h4zM72 157l-6 14h3l-5 10h16l-5-10h3zM170 146l-9 21h4l-6 14h22l-6-14h4z" fill="#317e6b"/>
            <path d="M86 42q4-1 7 2 2-4 6-5m18-5q5-2 8 2 3-5 7-5" fill="none" stroke="#4f8c7f" stroke-width="1.7" stroke-linecap="round"/>
          </g>
          <circle cx="110" cy="110" r="105" stroke="#e4efeb" fill="none" stroke-width="6"/>
          <circle id="focusArc" cx="110" cy="110" r="105" fill="none" stroke="currentColor" stroke-width="6"
              stroke-linecap="round" pathLength="100" stroke-dasharray="100" transform="rotate(-90 110 110)"/>
        </svg>
        <span id="focusStatus" role="status"></span>
        <strong id="focusClock" role="timer"></strong>
      </div>
      <form id="focusSetup">
        <label><span id="focusTaskLabel"></span><select id="focusTask"></select></label>
        <div class="zf-inputs">
          <label>专注（分钟）<input type="number" min="1" max="180" inputmode="numeric" required id="focusWork"></label>
          <label>休息（分钟）<input type="number" min="1" max="60" inputmode="numeric" required id="focusRest"></label>
        </div>
      </form>
      <div class="zf-current" id="focusCurrent">
        <strong id="focusName"></strong>
        <button class="link" id="focusComplete">标记待办完成</button>
      </div>
      <p id="focusStopHint" role="status" hidden></p>
      <div class="zf-actions">
        <button class="primary" id="focusMain" autofocus></button>
        <button class="secondary" id="focusOther"></button>
      </div>
      <details id="focusHistory">
        <summary>专注记录<span id="focusStats"></span></summary>
        <div id="focusEntries"></div>
      </details>`;
    mini = document.createElement('button');
    mini.id = 'focusMini';
    mini.hidden = true;
    mini.setAttribute('aria-haspopup','dialog');
    mini.innerHTML = '<svg width="18" height="18" viewBox="0 0 24 24" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><circle cx="12" cy="14" r="8"/><path d="M12 14V9M9 2h6m-3 0v3m6 3 2-2"/></svg><span></span>';
    notice = document.createElement('button');
    notice.id = 'focusNotice';
    notice.setAttribute('aria-live','polite');
    notice.hidden = true;
    document.body.append(dialog,mini,notice);
    mini.onclick = notice.onclick = () => open();
    $('Close').onclick = () => dialog.close();
    dialog.addEventListener('close',() => { stopping = false; tick(); });
    dialog.addEventListener('click',e => {
      if (e.target !== dialog) return;
      const b = dialog.getBoundingClientRect();
      if (e.clientX < b.left || e.clientX > b.right || e.clientY < b.top || e.clientY > b.bottom) dialog.close();
    });
    $('Setup').onsubmit = e => { e.preventDefault(); start('work'); };
    $('Setup').oninput = () => {
      if (!data.session && $('Setup').checkValidity()) {
        data.work = $('Work').valueAsNumber;
        data.rest = $('Rest').valueAsNumber;
        save(); tick();
      }
    };
    $('Sound').onchange = () => { data.sound = $('Sound').checked; enableSound(); save(); };
    $('Main').onclick = mainAction;
    $('Other').onclick = otherAction;
    $('Complete').onclick = () => {
      const id = data.session?.taskId;
      if (id && tasks().some(t => t.id === id && !t.done)) options.onComplete?.(id);
      render();
    };
    $('History').ontoggle = () => {
      if ($('History').open) $('History').scrollIntoView({block:'nearest'});
    };
    window.addEventListener('storage',e => {
      if (e.key !== key && e.key !== null) return;
      data = read(); stopping = false; render();
    });
    window.addEventListener('pageshow',tick);
    document.addEventListener('visibilitychange',tick);
  }

  function showHistory() {
    const list = $('Entries');
    dateShown = today();
    const completed = data.history.filter(h => D.format(new Date(h.end)) === dateShown);
    const minutes = completed.reduce((n,h) => n+h.minutes,0);
    $('Stats').textContent = '今日 ' + minutes + ' 分钟 · ' + completed.length + ' 次';
    list.replaceChildren();
    if (!data.history.length) list.textContent = '结束专注后，记录会显示在这里。';
    let offset = 0;
    function more() {
      const page = data.history.slice(offset,offset+30);
      for (const h of page) {
        const row = document.createElement('div'), date = new Date(h.end);
        const day = D.format(date);
        row.innerHTML = '<small></small><span></span><b></b>';
        row.firstChild.textContent = (day === dateShown ? '今天' : day.slice(5).replace('-','/')) + ' ' +
          D.pad(date.getHours()) + ':' + D.pad(date.getMinutes());
        row.children[1].textContent = h.title || '自由专注';
        row.lastChild.textContent = h.minutes + ' 分钟';
        row.title = day + ' ' + (h.title || '自由专注');
        list.append(row);
      }
      offset += page.length;
      if (offset < data.history.length) {
        const button = document.createElement('button');
        button.className = 'link'; button.textContent = '更早的记录';
        button.onclick = () => { button.remove(); more(); };
        list.append(button);
      }
    }
    more();
  }

  function render(taskId = $('Task').value) {
    notice.hidden = true;
    const s = data.session, rest = s?.mode === 'rest', done = s?.left === 0;
    const name = rest ? '休息' : '专注';
    dialog.dataset.phase = rest ? 'rest' : 'work';
    $('Setup').hidden = !!s;
    $('Current').hidden = !s || rest;
    $('Sound').checked = data.sound;
    $('Close').title = s && !done ? '收起计时器' : '关闭';
    $('Close').setAttribute('aria-label',$('Close').title);
    if (!s) {
      const day = selected(), select = $('Task');
      $('Work').value = data.work;
      $('Rest').value = data.rest;
      $('TaskLabel').textContent = '关联待办 · ' + (day === today() ? '今天' : day);
      select.replaceChildren(new Option('自由专注（不关联待办）',''));
      for (const task of D.order(tasks().filter(t => t.date === day && !t.done),'time')) {
        select.add(new Option((task.time ? task.time + '  ' : '') + task.title,task.id,false,task.id === taskId));
      }
    } else {
      const task = tasks().find(t => t.id === s.taskId);
      $('Name').textContent = (task?.title || s.title || '自由专注') + (task?.done ? ' · 已完成' : '');
      $('Complete').hidden = !done || !task || task.done || !options.onComplete;
    }
    $('Status').textContent = !s ? '准备专注' : done ? name + '结束' : s.deadline ? name + '中' : name + '已暂停';
    $('Main').textContent = !s ? '开始专注' : done ? rest ? '下一轮专注' : '休息 ' + data.rest + ' 分钟' :
      stopping ? '取消' : s.deadline ? '暂停' : '继续';
    $('Other').textContent = !s ? '开始休息' : done ? rest ? '关闭' : '跳过休息' : stopping ? '确认结束' : '结束';
    $('StopHint').hidden = !stopping;
    if (stopping) $('StopHint').textContent = rest ? '提前结束休息？' :
      '提前结束专注？只记录已专注的整分钟，不满 1 分钟不计入记录。';
    showHistory();
    tick();
  }

  function tick() {
    clearTimeout(timeout);
    const s = data.session;
    const left = s ? remaining(s) : data.work * 60000;
    if (s?.deadline && !left) {
      // A second window may have already handled the same deadline.
      const latest = read();
      if ($('Warning').hidden && latest.session?.deadline !== s.deadline) {
        data = latest; stopping = false; render(); return;
      }
      const elapsed = Date.now() - s.deadline;
      finish(s.deadline);
      if (!dialog.open) {
        notice.textContent = s.mode === 'rest' ? '休息结束 · 开始下一轮' : '专注结束 · 查看记录';
        notice.hidden = false;
        scheduleNotice();
      }
      if (elapsed < 10000) ring();
      return;
    }
    if (!notice.hidden) scheduleNotice();
    $('Clock').textContent = clock(left);
    $('Arc').style.strokeDashoffset = s ? 100 * (1-left/s.total) : 0;
    mini.hidden = !left || !s || dialog.open;
    if (!mini.hidden) mini.lastChild.textContent = (s.deadline ? s.mode === 'rest' ? '休息 ' : '专注 ' : '已暂停 ') + clock(left);
    if (dateShown !== today()) showHistory();
    if (s?.deadline) timeout = setTimeout(tick, left % 1000 || 1000);
  }
  function scheduleNotice() {
    if (!document.hidden) timeout = setTimeout(() => { notice.hidden = true; },15000);
  }

  function start(mode) {
    if (!data.session && !$('Setup').reportValidity()) return;
    enableSound();
    const id = data.session?.taskId || $('Task').value;
    const task = tasks().find(t => t.id === id && !t.done);
    const total = data[mode] * 60000;
    data.session = {mode,total,left:total,deadline:Date.now()+total,
      taskId:task?.id || '',title:task?.title || ''};
    save(); render();
  }
  function finish(end) {
    const s = data.session;
    if (s.mode === 'work') {
      const minutes = Math.floor((s.total - remaining(s))/60000);
      if (minutes) data.history.unshift({title:s.title,taskId:s.taskId,end,minutes});
      if (!minutes) data.session = null;
    }
    if (data.session) { s.left = 0; s.deadline = 0; }
    stopping = false;
    save(); render();
  }
  function mainAction() {
    const s = data.session;
    if (!s) return start('work');
    if (stopping) { stopping = false; return render(); }
    if (!s.left) {
      if (s.mode === 'work') return start('rest');
      const {taskId} = s;
      data.session = null;
      save(); render(taskId); return;
    } else if (s.deadline) {
      const left = remaining(s);
      if (!left) return tick();
      s.left = left; s.deadline = 0;
    } else {
      enableSound();
      s.deadline = Date.now()+s.left;
    }
    save(); render();
  }
  function otherAction() {
    const s = data.session;
    if (!s) return start('rest');
    if (!s.left) {
      data.session = null;
      save(); render(s.taskId);
      if (s.mode === 'rest') dialog.close();
    } else if (stopping) finish(Date.now());
    else { stopping = true; render(); }
  }

  function init(config = {}) {
    Object.assign(options,config);
    if (dialog) return;
    mount();
    data = read();
    render(data.session?.taskId);
  }
  function open(config = {}) {
    for (const key of ['state','selected','onComplete']) if (config[key]) options[key] = config[key];
    init();
    stopping = false;
    $('History').open = false;
    render(config.taskId || data.session?.taskId);
    if (!dialog.open) dialog.showModal();
    dialog.scrollTop = 0;
    mini.hidden = true;
    if (data.session?.left) enableSound();
  }
  window.ZakFocus = {init,open};
})();
