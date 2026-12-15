/* Plain script so the same code works on file:// and on a static HTTPS host. */
(function (root) {
  'use strict';
  const pad = n => String(n).padStart(2, '0');
  const format = d => [d.getFullYear(), pad(d.getMonth() + 1), pad(d.getDate())].join('-');
  const asDate = s => new Date(s + 'T12:00:00');
  const validDate = s => typeof s === 'string' && /^(?:[1-9]\d{3})-\d\d-\d\d$/.test(s) && format(asDate(s)) === s;
  function shift(s, days) {
    const d = asDate(s);
    d.setDate(d.getDate() + days);
    return format(d);
  }
  const monday = s => shift(s, -(asDate(s).getDay() + 6) % 7);
  const monthStart = s => s.slice(0, 8) + '01';
  function nextMonth(s, delta) {
    const d = asDate(monthStart(s));
    d.setMonth(d.getMonth() + delta);
    return format(d);
  }
  function calendar(s) {
    const start = monday(monthStart(s)), end = nextMonth(s, 1);
    return Array.from({length: shift(start, 35) < end ? 42 : 35}, (_,i) => shift(start, i));
  }
  function stats(tasks) {
    const total = tasks.length, done = tasks.reduce((a, t) => a + Number(t.done), 0);
    return { total, done, left: total - done, percent: total ? Math.round(100 * done / total) : 0 };
  }
  const colors = ['#3081d3','#eb9044','#916bce','#22a47d','#de698a','#658394','#be9336','#dd6256'];
  const fresh = () => ({version:1, categories:['工作','生活','学习','健康'].map((name,i) => ({name, id:'c'+i, color:i})), tasks:[]});
  const id = () => Array.from(crypto.getRandomValues(new Uint32Array(4)), v => v.toString(36)).join('-');
  function demo(today) {
    const state = fresh();
    const add = (date, title, time, cat, important, done) => state.tasks.push({
      id:id(), date, title, time, cat:'c'+cat, important, done, notes:'', sample:true
    });
    [
      ['整理本周项目计划','09:30',0,true,false],
      ['和设计团队过一遍新方案','11:00',0,false,false],
      ['取快递，补充咖啡豆','14:00',1,false,false],
      ['傍晚慢跑 5 公里','18:30',3,false,false],
      ['晨间拉伸 15 分钟','07:30',3,false,true],
      ['阅读《设计心理学》第二章','08:00',2,false,true],
      ['回复客户邮件','09:00',0,false,true]
    ].forEach(row=>add(today,...row));
    const ideas = ['喝够八杯水','复习英语单词','记录今天的开销','整理会议纪要','散步 30 分钟','读书半小时','准备明天的早餐','检查收件箱'];
    [-6,-5,-4,-3,-2,-1,1,2,4,7].forEach((n,i)=>{
      const total=[5,7,4,8,5,6,2,1,2,1][i], done=[3,5,3,6,2,5,0,0,0,0][i];
      for(let j=0;j<total;j++) add(shift(today,n),ideas[j],'',3-j%4,false,j<done);
    });
    return state;
  }
  function order(tasks, mode) {
    const time = (a,b) => (a.time || '99:99').localeCompare(b.time || '99:99');
    const priority = (a,b) => Number(b.important) - Number(a.important);
    return [...tasks].sort((a,b) => Number(a.done)-Number(b.done) ||
      (mode === 'created' ? 0 : mode === 'priority' ? priority(a,b) || time(a,b) : time(a,b) || priority(a,b)));
  }
  function validate(data,allowTrash=true) {
    function check(condition) { if (!condition) throw new Error('文件格式或数据无效，请选择 Zak Daily 导出的备份'); }
    const string = (s,max) => typeof s === 'string' && s.length <= max;
    const key = s => typeof s==='string' && /^[a-zA-Z0-9_-]{1,80}$/.test(s);
    check(data && data.version===1 && Array.isArray(data.tasks) && Array.isArray(data.categories));
    const cats = new Set(), ids = new Set();
    const categories = data.categories.map(c => {
      check(c && key(c.id) && !cats.has(c.id) && string(c.name,16) && c.name.trim() &&
        Number.isInteger(c.color) && colors[c.color]);
      cats.add(c.id);
      return {id:c.id,name:c.name.trim(),color:c.color};
    });
    const tasks = data.tasks.map(t => {
      check(t && key(t.id) && !ids.has(t.id) && validDate(t.date) && string(t.title,150) && t.title.trim() &&
        string(t.notes,2000) && string(t.time,5) && (!t.time || /^([01]\d|2[0-3]):[0-5]\d$/.test(t.time)) &&
        (t.cat==='' || cats.has(t.cat)) && typeof t.important === 'boolean' && typeof t.done === 'boolean');
      const extra={};
      if(t.duration!==undefined) {
        check(Number.isInteger(t.duration)&&t.duration>=1&&t.duration<=1440);
        extra.duration=t.duration;
      }
      if(t.repeat!==undefined) {
        check(['none','daily','workdays','weekly','monthly'].includes(t.repeat));
        extra.repeat=t.repeat;
      }
      if(t.remind!==undefined){check(typeof t.remind==='boolean');extra.remind=t.remind;}
      if(t.lead!==undefined){check([0,5,10,15,30,60,1440].includes(t.lead));extra.lead=t.lead;}
      if(t.anchor!==undefined){check(Number.isInteger(t.anchor)&&t.anchor>0&&t.anchor<=31);extra.anchor=t.anchor;}
      if(t.nextId!==undefined){check(key(t.nextId));extra.nextId=t.nextId;}
      if(t.subtasks!==undefined){
        check(Array.isArray(t.subtasks)&&t.subtasks.length<=100);
        extra.subtasks=t.subtasks.map(s=>{
          check(s&&string(s.title,150)&&s.title.trim()&&typeof s.done==='boolean');
          return {title:s.title.trim(),done:s.done};
        });
      }
      ids.add(t.id);
      return {id:t.id,title:t.title.trim(),date:t.date,time:t.time,cat:t.cat,important:t.important,done:t.done,notes:t.notes,...extra,...(t.sample===true?{sample:true}:{})};
    });
    const checked={version:1,categories,tasks};
    if(allowTrash&&data.trash!==undefined){
      check(Array.isArray(data.trash)&&data.trash.length<=500);
      const archived=data.trash.map(row=>{
        check(row&&Number.isSafeInteger(row.deletedAt)&&row.deletedAt>0&&row.deletedAt<8.64e15&&row.task);
        return row.task;
      });
      const stored=validate({version:1,categories,tasks:archived},false).tasks;
      checked.trash=stored.map((task,i)=>({task,deletedAt:data.trash[i].deletedAt}))
        .filter(row=>!ids.has(row.task.id)&&Date.now()-row.deletedAt<30*86400000);
    }
    return checked;
  }
  const model = {pad, format, asDate, validDate, shift, monday, monthStart, nextMonth, calendar, stats, colors, fresh, id, demo, order, validate};
  if (typeof module !== 'undefined' && module.exports) module.exports = model;
  else root.Daily = model;
})(globalThis);
