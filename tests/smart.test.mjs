import {test} from 'node:test';
import assert from 'node:assert/strict';
import S from '../web/smart.js';
import D from '../web/model.js';

const today = '2026-12-30', selected = '2027-01-02'; // Wednesday, Saturday
const parse = (text,opts={}) => S.parse(text,{today,selected,now:'23:45',...opts});
const dates = text => parse(text).map(t => t.date);

test('批量录入识别口语、清单、优先级和时长，逗号沿用日期，换行回到所选日', () => {
  const tasks = parse('明天下午三点半开项目会 45分钟 #工作 !，晚上7点跑步半小时\n取快递；后天复习英语');
  assert.deepEqual(tasks[0],{title:'开项目会',date:'2026-12-31',time:'15:30',cat:'c0',important:true,
    notes:'',duration:45,subtasks:[],repeat:'none'});
  assert.deepEqual(tasks.slice(1).map(t => [t.title,t.date,t.time,t.cat,t.duration]),[
    ['跑步','2026-12-31','19:00','c3',30],['取快递',selected,'','c1',30],['复习英语','2027-01-01','','c2',30]
  ]);
  assert.deepEqual(parse('! ；\n，明天；  '),[]);
});
test('跨月、跨年、闰年和自然周日期', () => {
  assert.deepEqual(dates('周一开会；本周一开会；下星期五复习；下下周日游泳；三天后旅行；明早七点散步'),[
    '2027-01-04','2026-12-28','2027-01-08','2027-01-17','2027-01-02','2026-12-31'
  ]);
  assert.deepEqual(dates('1月2日写周报；2月29日旅行；2026-11-25体检；下个月12号吃饭；10/15开会'),[
    selected,'2028-02-29','2026-11-25','2027-01-12','2027-10-15'
  ]);
  assert.equal(parse('2027-02-29 25:61 无效时间')[0].title,'2027-02-29 25:61 无效时间');
  assert.equal(parse('准备明天的早餐')[0].date,selected);
});
test('时段、中文数词、跨零点倒计时与全角输入', () => {
  const tasks = parse('明早六点三刻练习瑜伽一小时二十分；下午两点到四点半整理文件；０９：４０-１１：００ 开会；半小时后提醒我喝水；早上 9 点 30 分整理表格；晚上跑步');
  assert.deepEqual(tasks.map(t => [t.title,t.time,t.duration]),[
    ['练习瑜伽','06:45',80],['整理文件','14:00',150],['开会','09:40',80],
    ['喝水','00:15',30],['整理表格','09:30',30],['跑步','19:00',30]
  ]);
  assert.equal(tasks[3].date,'2026-12-31');
});
test('重复周期的首日，周末开始的工作日任务移至下周一', () => {
  assert.deepEqual(parse('每周五17:00写周报；工作日早上八点背单词；每天午后喝水；每月1号交房租')
    .map(t => [t.repeat,t.date,t.time]),[
      ['weekly','2027-01-01','17:00'],['workdays','2027-01-04','08:00'],
      ['daily',selected,'14:00'],['monthly','2027-01-01','']
    ]);
});
test('多个星期几分成独立的每周重复待办，日常词语不误判为日期', () => {
  const tasks = parse('每周一、三、五下午三到五点打球；整理本周工作日志；3号会议室开会；明早跑步');
  assert.deepEqual(tasks.slice(0,3).map(t => [t.title,t.date,t.time,t.duration,t.repeat]),[
    ['打球','2027-01-04','15:00',120,'weekly'],['打球',today,'15:00',120,'weekly'],
    ['打球','2027-01-01','15:00',120,'weekly']
  ]);
  assert.equal(tasks[3].title,'整理本周工作日志');
  assert.equal(tasks[4].title,'3号会议室开会');
  assert.equal(tasks[5].time,'08:00');
});
test('按名称匹配自定义清单，显式标签优先，保留备注与子任务原文', () => {
  const categories = [...D.fresh().categories,{id:'food',name:'生活采购',color:5}];
  const [food,review,report] = parse('采购食材 #生活采购：鸡蛋、牛奶、面包；读书 备注：明天看第3章，别忘了！；明天下午两点半，确认报价，45 分钟，紧急，#学习',{categories});
  assert.equal(food.cat,'food');
  assert.deepEqual(food.subtasks,['鸡蛋','牛奶','面包'].map(title => ({title,done:false})));
  assert.equal(review.notes,'明天看第3章，别忘了！');
  assert.equal(review.important,false);
  assert.equal(review.date,selected);
  assert.deepEqual([report.time,report.title,report.duration,report.important,report.cat],['14:30','确认报价',45,true,'c2']);
  assert.equal(parse('开会',{categories:[]})[0].cat,'');
});
const task = (id,duration,props={}) => ({id,duration,time:'',date:today,done:false,...props});
const plan = (tasks,opts={}) => S.plan(tasks,{date:today,start:'09:00',end:'12:00',breakMinutes:10,...opts});
test('排期固定时段两侧保留休息时间，优先安排重要项，短任务填空，输入不变', () => {
  const tasks = [task('small',20),task('fixed',40,{time:'09:40'}),task('big',60,{important:true}),
    task('long',90),task('other',30,{date:selected}),task('done',10,{done:true})];
  const copy = structuredClone(tasks);
  const {items,skipped} = plan(tasks);
  assert.deepEqual(items.map(t => [t.id,t.date,t.time]),[['small',today,'09:00'],['big',today,'10:30']]);
  assert.deepEqual(skipped.map(t => t.id),['long']);
  assert.deepEqual(copy,tasks);
});
test('重叠和跨范围日程、当前时间、零间隔和指定顺序', () => {
  const tasks = [task('a',45,{time:'08:30'}),task('b',30,{time:'09:00'}),task('c',15),task('d',40,{important:true})];
  assert.deepEqual(plan(tasks).items.map(t => [t.id,t.time]),[['d','09:40'],['c','10:30']]);
  assert.deepEqual(plan(tasks,{now:'10:33',preserveOrder:true,breakMinutes:0}).items.map(t => [t.id,t.time]),[['c','10:35'],['d','10:50']]);
  assert.equal(plan(tasks,{now:'12:05'}).skipped.length,2);
  assert.equal(plan(tasks,{end:'08:00'}).skipped.length,2);
  assert.equal(plan([task('x',180)]).items[0].time,'09:00');
});
