/* Calendar calculations are local to the device, including across DST changes. */
(function(root) {
  'use strict';
  const D = root.Daily || require('./model.js');
  const repeats={none:'不重复',daily:'每天',workdays:'周一至周五',weekly:'每周',monthly:'每月'};
  function nextDate(date, repeat, anchor=+date.slice(-2)) {
    if (!Object.hasOwn(repeats,repeat)||repeat==='none') return null;
    if (repeat==='monthly') {
      const start=D.nextMonth(date,1);
      if(!D.validDate(start))return null;
      const last=new Date(D.asDate(start));last.setMonth(last.getMonth()+1,0);
      return start.slice(0,8)+D.pad(Math.min(anchor,last.getDate()));
    }
    let next=D.shift(date,repeat==='weekly'?7:1);
    if (repeat==='workdays') while ([0,6].includes(D.asDate(next).getDay())) next=D.shift(next,1);
    return D.validDate(next)?next:null;
  }
  // A completed occurrence retains its successor id to avoid duplicate generation on undo/redo.
  function toggle(state,t) {
    t.done=!t.done;
    if(!t.done||!t.repeat||t.repeat==='none'||t.nextId)return null;
    const anchor=t.anchor||+t.date.slice(-2);
    const date=nextDate(t.date,t.repeat,anchor);
    if(!date)return null;
    const child={...t,id:D.id(),date,anchor,done:false,subtasks:(t.subtasks||[]).map(s=>({...s,done:false}))};
    t.nextId=child.id;state.tasks.unshift(child);return child;
  }
  const minutes=t=>+t.slice(0,2)*60 + +t.slice(3,5);
  function conflicts(tasks) {
    const clashes=new Set();
    const byDate=tasks.filter(t=>!t.done&&t.time).sort((a,b)=>(a.date+a.time).localeCompare(b.date+b.time));
    let last,until=-Infinity;
    for(const t of byDate){
      const start=Date.parse(t.date)/60000+minutes(t.time),end=start+(t.duration||30);
      if(start<until){clashes.add(t.id);clashes.add(last.id);}
      if(end>until){until=end;last=t;}
    }
    return clashes;
  }
  function applyPlan(state, {create=[],reschedule=[]}) {
    if(!Array.isArray(create)||!Array.isArray(reschedule)||!create.length&&!reschedule.length)throw new Error('请先选择待办');
    const changed=new Map(reschedule.map(t=>[t.id,t]));
    if (changed.size!==reschedule.length)throw new Error('排程包含重复的待办');
    const existing=state.tasks.map(t=>{
      const edit=changed.get(t.id);
      if(!edit)return t;
      changed.delete(t.id);
      if(t.done||t.time||!edit.time||t.date!==edit.date)throw new Error('待办已经变化，请重新生成排程');
      return {...t,time:edit.time};
    });
    if(changed.size)throw new Error('找不到部分待办，请刷新');
    const drafts=create.map(t=>({id:D.id(),title:t.title,date:t.date,time:t.time||'',cat:t.cat||'',notes:t.notes||'',
      important:!!t.important,done:false,duration:t.duration||30,subtasks:t.subtasks||[],repeat:t.repeat||'none',remind:false}));
    const result=D.validate({...state,tasks:[...drafts,...existing]});
    const edited=new Set(reschedule.map(e=>e.id));
    const clashes=conflicts(result.tasks);
    if([...edited].some(id=>clashes.has(id)))throw new Error('排程与已有时间冲突，请调整后再试');
    return result;
  }
  function reminders(tasks,now=Date.now()){
    return tasks.filter(t=>t.remind&&t.time&&!t.done).map(t=>({
      id:t.id,title:t.title,at:new Date(t.date+'T'+t.time+':00').getTime()-(t.lead||0)*60000
    })).filter(x=>Number.isFinite(x.at)&&x.at>now-3600000).sort((a,b)=>a.at-b.at);
  }
  // RFC 5545 text escaping and folding by UTF-8 octets, without cutting a code point.
  const escapeIcs=s=>s.replace(/\\/g,'\\\\').replace(/\r\n?|\n/g,'\\n').replace(/[,;]/g,c=>'\\'+c);
  function fold(line){
    let out='',n=0;
    const encoder=new TextEncoder();
    for(const c of line){
      const len=encoder.encode(c).length;
      if(n+len>75){out+='\r\n ';n=1;}
      out+=c;n+=len;
    }
    return out;
  }
  function ics(tasks){
    const lines=['BEGIN:VCALENDAR','VERSION:2.0','PRODID:-//Zak Daily//Calendar 1.1//ZH','CALSCALE:GREGORIAN'];
    const stamp=new Date().toISOString().replace(/[-:]/g,'').slice(0,15)+'Z';
    const compact=d=>d.replaceAll('-','');
    const local=d=>compact(D.format(d))+'T'+D.pad(d.getHours())+D.pad(d.getMinutes())+'00';
    for(const t of tasks) {
      lines.push('BEGIN:VEVENT','UID:'+t.id+'@zak-daily.local','DTSTAMP:'+stamp,'SUMMARY:'+escapeIcs(t.title));
      if (t.time) {
        const start=new Date(t.date+'T'+t.time+':00');
        lines.push('DTSTART:'+local(start),'DTEND:'+local(new Date(start.getTime()+60000*(t.duration||30))));
      } else lines.push('DTSTART;VALUE=DATE:'+compact(t.date),'DTEND;VALUE=DATE:'+compact(D.shift(t.date,1)));
      const notes=[t.notes,...(t.subtasks||[]).map(s=>(s.done?'[x] ':'[ ] ')+s.title)].filter(Boolean).join('\n');
      if(notes)lines.push('DESCRIPTION:'+escapeIcs(notes));
      if(t.important)lines.push('PRIORITY:1');
      if(t.remind&&t.time)lines.push('BEGIN:VALARM','TRIGGER:-PT'+(t.lead||0)+'M','ACTION:DISPLAY','DESCRIPTION:'+escapeIcs(t.title),'END:VALARM');
      lines.push('END:VEVENT');
    }
    lines.push('END:VCALENDAR');
    return lines.map(fold).join('\r\n')+'\r\n';
  }
  const api={repeats,nextDate,toggle,conflicts,applyPlan,reminders,ics};
  if(typeof module!=='undefined'&&module.exports)module.exports=api;
  else root.ZakPlanner=api;
})(globalThis);
