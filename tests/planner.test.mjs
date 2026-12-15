import { test } from 'node:test';
import assert from 'node:assert/strict';
import P from '../web/planner.js';
import D from '../web/model.js';

const task=(id,extra={})=>({id,title:'准备一份报告',date:'2027-01-31',time:'',cat:'',important:false,notes:'',done:false,duration:60,...extra});
test('月末重复保留原始日号，取消再完成不会重复生成',()=>{
  const a=task('x',{repeat:'monthly',subtasks:[{title:'找资料',done:true}]});
  const data={...D.fresh(),tasks:[a]};
  const next=P.toggle(data,a);
  assert.equal(next.date,'2027-02-28');
  assert.equal(next.subtasks[0].done,false);
  assert.equal(a.subtasks[0].done,true);
  P.toggle(data,a);P.toggle(data,a);
  assert.equal(data.tasks.length,2);
  assert.equal(P.toggle(data,next).date,'2027-03-31');
  assert.equal(P.nextDate('2028-01-31','monthly'),'2028-02-29');
  assert.equal(P.nextDate('2027-01-01','workdays'),'2027-01-04');
  assert.equal(P.nextDate('2027-12-25','weekly'),'2028-01-01');
  assert.deepEqual(D.validate(data),data);
});
test('排程拒绝冲突、重复或过期修改，不改变固定事项',()=>{
  const state={...D.fresh(),tasks:[task('new'),task('fixed',{time:'10:00'})]};
  const move=time=>({id:'new',time,date:'2027-01-31'});
  const applied=P.applyPlan(state,{reschedule:[move('09:00')]});
  assert.equal(applied.tasks[0].time,'09:00');
  assert.equal(state.tasks[0].time,'');
  assert.throws(()=>P.applyPlan(state,{reschedule:[move('09:01')]}));
  assert.throws(()=>P.applyPlan(state,{reschedule:[move('11:00'),move('12:00')]}));
  assert.throws(()=>P.applyPlan(state,{reschedule:[{...move('12:00'),id:'fixed'}]}));
  assert.throws(()=>P.applyPlan(state,{create:[{...task('z'),date:'2027-02-29'}]}));
  assert.equal(P.conflicts([task('a',{time:'23:45'}),task('b',{date:'2027-02-01',time:'00:05'})]).size,2);
});
test('备份格式约束并兼容 1.0，拒绝异常时长子任务与提醒',()=>{
  assert.deepEqual(D.validate(D.fresh()),D.fresh());
  for(const fields of [{subtasks:[{}]},{duration:0},{remind:'yes'},{repeat:'custom'},{lead:-10}]){
    assert.throws(()=>D.validate({...D.fresh(),tasks:[task('1',fields)]}));
  }
});
test('提醒时间按本地时区计算并排除已完成的任务',()=>{
  const t=task('1',{time:'09:30',remind:true,lead:30});
  const list=P.reminders([t,{...t,id:'2',done:true}],new Date('2027-01-31T08:30:00').getTime());
  assert.equal(list.length,1);
  assert.equal(list[0].at,new Date('2027-01-31T09:00:00').getTime());
});
test('日历导出可跨日，折叠长中文标题并转义分隔符',()=>{
  const data=P.ics([task('a',{time:'23:30',title:'周三汇报'.repeat(30),remind:true,lead:10,notes:'第一行\n第二行;附件,说明'}),task('b')]);
  assert.ok(data.split('\r\n').every(line=>Buffer.byteLength(line)<=75));
  assert.match(data,/DTEND:20270201T003000/);
  assert.match(data,/DTEND;VALUE=DATE:20270201/);
  assert.ok(data.includes('第一行\\n第二行\\;附件\\,说明'));
  assert.ok(data.includes('TRIGGER:-PT10M'));
});
test('最近删除在重启时可恢复，过期数据被清理，异常条目不覆盖原备份',()=>{
  const data={...D.fresh(),trash:[{task:task('a'),deletedAt:Date.now()},{task:task('b'),deletedAt:Date.now()-31*86400000}]};
  assert.deepEqual(D.validate(data).trash,[data.trash[0]]);
  assert.throws(()=>D.validate({...data,trash:[{task:task('bad',{date:'2027-02-29'}),deletedAt:Date.now()}]}));
});
