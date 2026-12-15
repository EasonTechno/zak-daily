package com.zakdaily.app;

import android.app.*;
import android.text.InputType;
import android.view.*;
import android.widget.*;
import org.json.*;
import java.time.*;
import java.util.*;

final class Editor extends Ui {
    Editor(MainActivity a){super(a);}
    private Spinner choice(LinearLayout box,String label,List<String> labels,int index){
        add(box,text(label,13,SUB,true),13);
        Spinner spinner=new Spinner(a);
        ArrayAdapter<String> adapter=new ArrayAdapter<>(a,android.R.layout.simple_spinner_item,labels);
        adapter.setDropDownViewResource(android.R.layout.simple_spinner_dropdown_item);
        spinner.setAdapter(adapter);spinner.setSelection(Math.max(0,index));spinner.setMinimumHeight(dp(46));
        add(box,spinner,3);return spinner;
    }
    private void dateField(LinearLayout box,String label,String[] value,boolean optional){
        add(box,text(label,13,SUB,true),14);
        LinearLayout group=row();
        TextView button=pill(value[0].isEmpty()?"选择日期":value[0],false,null);
        action(button,()->{
            LocalDate current=value[0].isEmpty()?a.selected:LocalDate.parse(value[0]);
            new DatePickerDialog(a,(dialog,y,m,d)->{
                value[0]=LocalDate.of(y,m+1,d).toString();button.setText(value[0]);
            },current.getYear(),current.getMonthValue()-1,current.getDayOfMonth()).show();
        });
        flex(group,button);
        if(optional){gap(group,7);group.addView(pill("清除",false,()->{value[0]="";button.setText("选择日期");}));}
        add(box,group,6);
    }
    void show(JSONObject original){
        JSONObject base=a.state;
        boolean fresh=original==null;
        JSONObject t=fresh?obj():original;
        LinearLayout body=stack();
        EditText name=field(body,"标题",t.optString("title"),"准备做什么？",150,false);
        CheckBox important=check(body,"标为重要",t.optBoolean("important"));
        CheckBox inbox=check(body,"先放入收件箱，稍后安排",t.optBoolean("inbox"));
        LinearLayout schedule=stack();
        String[] date={t.optString("date").isEmpty()?a.selected.toString():t.optString("date")};
        String[] time={t.optString("time")};
        dateField(schedule,"计划日期",date,false);
        LinearLayout hour=row();TextView clock=pill(time[0].isEmpty()?"设置时间":time[0],false,null);
        action(clock,()->{
            LocalTime now=time[0].isEmpty()?LocalTime.of(9,0):LocalTime.parse(time[0]);
            new TimePickerDialog(a,(dialog,h,m)->{
                time[0]=String.format(Locale.ROOT,"%02d:%02d",h,m);clock.setText(time[0]);
            },now.getHour(),now.getMinute(),true).show();
        });
        flex(hour,clock);gap(hour,7);hour.addView(pill("清除",false,()->{time[0]="";clock.setText("设置时间");}));add(schedule,hour,8);
        List<Integer> lead=new ArrayList<>(Arrays.asList(-1,0,5,10,15,30,60,1440));
        int oldLead=t.optBoolean("remind")?t.optInt("lead"):-1;
        if(!lead.contains(oldLead))lead.add(oldLead);
        List<String> reminders=new ArrayList<>();
        for(int n:lead)reminders.add(n<0?"不提醒":n==0?"准时提醒":n==1440?"提前一天":"提前 "+n+" 分钟");
        Spinner remind=choice(schedule,"通知",reminders,lead.indexOf(oldLead));
        List<String> repeats=Arrays.asList("none","daily","workdays","weekly","monthly");
        Spinner repeat=choice(schedule,"重复",Arrays.asList("不重复","每天","工作日","每周","每月"),repeats.indexOf(t.optString("repeat")));
        add(body,schedule,0);schedule.setVisibility(inbox.isChecked()?View.GONE:View.VISIBLE);
        inbox.setOnCheckedChangeListener((v,checked)->schedule.setVisibility(checked?View.GONE:View.VISIBLE));
        EditText duration=field(body,"时长（分钟）",""+t.optInt("duration",30),"1 至 1440",4,false);
        duration.setInputType(InputType.TYPE_CLASS_NUMBER);
        List<String> names=new ArrayList<>(),ids=new ArrayList<>();
        names.add("未分类");ids.add("");
        JSONArray groups=rows(a.state,"categories");
        for(int i=0;i<groups.length();i++){
            JSONObject group=groups.optJSONObject(i);names.add(group.optString("name"));ids.add(group.optString("id"));
        }
        Spinner category=choice(body,"清单",names,ids.indexOf(t.optString("cat")));
        String[] deadline={t.optString("deadline")};dateField(body,"截止日期",deadline,true);
        JSONArray tags=rows(t,"tags");StringJoiner oldTags=new StringJoiner("，");
        for(int i=0;i<tags.length();i++)oldTags.add(tags.optString(i));
        EditText tagInput=field(body,"标签",oldTags.toString(),"多个标签用逗号分隔",350,false);
        EditText notes=field(body,"备注",t.optString("notes"),"补充细节",2000,true);
        JSONArray steps=rows(t,"subtasks");ArrayList<CheckBox> items=new ArrayList<>();
        for(int i=0;i<steps.length();i++){
            JSONObject step=steps.optJSONObject(i);items.add(check(body,step.optString("title"),step.optBoolean("done")));
        }
        EditText extra=field(body,"新增步骤","","每行一个步骤",4000,true);
        final AlertDialog[] modal=new AlertDialog[1];
        if(!fresh){
            TextView remove=menu("移到最近删除",()->confirm("移除待办？","可从最近删除中恢复。","移除",()->{
                modal[0].dismiss();if(base!=a.state){a.message("日程已变化，请重试。");return;}a.change("remove","id",t.optString("id"));
            }));
            remove.setTextColor(RED);add(body,remove,20);
        }
        modal[0]=sheet(fresh?"添加待办":"编辑待办",body,"保存",()->{
            if(base!=a.state){a.message("日程已变化，请重新打开待办。");return true;}
            String title=name.getText().toString().trim();boolean pending=inbox.isChecked();
            if(title.isEmpty()){name.setError("请输入标题");name.requestFocus();return false;}
            int min;
            try{min=Integer.parseInt(duration.getText().toString());}catch(NumberFormatException e){min=0;}
            if(min<1||min>1440){duration.setError("请输入 1 至 1440");duration.requestFocus();return false;}
            int before=pending?-1:lead.get(remind.getSelectedItemPosition());
            if(before>=0&&time[0].isEmpty()){a.message("开启提醒前，请设置时间。");return false;}
            JSONArray nextTags=new JSONArray();
            for(String val:tagInput.getText().toString().split("[,，]")){
                if(val.trim().isEmpty())continue;
                if(nextTags.length()>=12||val.trim().length()>24){a.message("最多 12 个标签，每个不超过 24 字。");return false;}
                nextTags.put(val.trim());
            }
            JSONArray children=new JSONArray();
            for(CheckBox item:items)children.put(obj("title",item.getText().toString(),"done",item.isChecked()));
            for(String line:extra.getText().toString().split("\n")){
                if(line.trim().isEmpty())continue;
                if(children.length()>=100||line.trim().length()>150){a.message("最多 100 个步骤，每个不超过 150 字。");return false;}
                children.put(obj("title",line.trim(),"done",false));
            }
            JSONObject task=obj("title",title,"date",pending?"":date[0],"time",pending?"":time[0],"duration",min,
                    "important",important.isChecked(),"inbox",pending,"notes",notes.getText().toString(),
                    "cat",ids.get(category.getSelectedItemPosition()),"repeat",pending?"none":repeats.get(repeat.getSelectedItemPosition()),
                    "remind",before>=0,"lead",Math.max(0,before),"deadline",deadline[0],"tags",nextTags,"subtasks",children);
            if(!fresh)set(task,"id",t.optString("id"));
            if(pending)a.schedule.allTasks();else a.selected=LocalDate.parse(date[0]);
            a.change("save","task",task);
            if(before>=0)a.requestNotifications();
            return true;
        });
    }
    void categories(){
        LinearLayout body=stack();final AlertDialog[] dialog=new AlertDialog[1];
        JSONArray categories=rows(a.state,"categories");
        add(body,note("轻点清单名称可改名或移除。"),2);
        for(int i=0;i<categories.length();i++){
            JSONObject c=categories.optJSONObject(i);
            add(body,menu(c.optString("name"),()->{dialog[0].dismiss();category(c);}),9);
        }
        add(body,pill("＋  新建清单",true,()->{dialog[0].dismiss();category(null);}),14);
        dialog[0]=sheet("清单管理",body,null,null);
    }
    private void category(JSONObject old){
        LinearLayout body=stack();
        EditText name=field(body,"名称",old==null?"":old.optString("name"),"清单名称",60,false);
        String id=old==null?UUID.randomUUID().toString():old.optString("id");
        final AlertDialog[] dialog=new AlertDialog[1];
        if(old!=null)add(body,menu("移除此清单",()->confirm("确认移除清单？","其中的待办会保留并改为未分类。","移除",()->{
            JSONObject next=copy(a.state);JSONArray groups=rows(next,"categories");
            for(int i=groups.length()-1;i>=0;i--)if(id.equals(groups.optJSONObject(i).optString("id")))groups.remove(i);
            JSONArray tasks=rows(next,"tasks");
            for(int i=0;i<tasks.length();i++){
                JSONObject task=tasks.optJSONObject(i);if(id.equals(task.optString("cat")))set(task,"cat","");
            }
            dialog[0].dismiss();a.schedule.allTasks();a.replace(next);
        })),16);
        dialog[0]=sheet(old==null?"新建清单":"编辑清单",body,"保存",()->{
            String value=name.getText().toString().trim();
            if(value.isEmpty()){name.setError("请填写名称");return false;}
            JSONObject next=copy(a.state);JSONArray groups=rows(next,"categories");
            if(old==null)groups.put(obj("id",id,"name",value,"color",groups.length()%COLORS.length));
            else set(find(next,"categories",id),"name",value);
            a.replace(next);return true;
        });
    }
}
