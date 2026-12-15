package com.zakdaily.app;

import android.app.AlertDialog;
import android.graphics.*;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.RippleDrawable;
import android.content.res.ColorStateList;
import android.text.InputType;
import android.text.InputFilter;
import android.view.*;
import android.widget.*;

import org.json.*;
import java.util.function.BooleanSupplier;

import static android.view.ViewGroup.LayoutParams.*;

/** Native controls shared by the schedule, editor and service sheets. */
class Ui {
    static final int PAPER=0xfff4f8f6, PANEL=0xffffffff, INK=0xff17352f, SUB=0xff5d746f,
            PINE=0xff096747, MINT=0xffd9f3e6, LINE=0xffdfebe5, AMBER=0xffad5609, RED=0xffb13244;
    static final int[] COLORS={0xff257bd0,0xffd07c27,0xff8861bb,0xff208566,0xffca5679,0xff658394,0xffaf891b,0xffd7564c};
    static final String[] WEEK={"一","二","三","四","五","六","日"};
    final MainActivity a;
    Ui(MainActivity a) {this.a=a;}
    static JSONObject obj(Object... fields) {return set(new JSONObject(),fields);}
    static JSONObject set(JSONObject o,Object... fields) {
        try {
            for(int i=0;i<fields.length;i+=2) o.put((String)fields[i],fields[i+1]);
            return o;
        } catch(JSONException e){throw new IllegalArgumentException();}
    }
    static JSONObject copy(JSONObject o) {
        try {return new JSONObject(o.toString());}
        catch(JSONException e){throw new IllegalArgumentException();}
    }
    static JSONArray rows(JSONObject state,String key) {
        JSONArray items=state.optJSONArray(key);
        return items==null?new JSONArray():items;
    }
    static JSONObject find(JSONObject state,String kind,String id){
        JSONArray items=rows(state,kind);
        for(int i=0;i<items.length();i++){
            JSONObject item=items.optJSONObject(i);
            if(item!=null&&id.equals(item.optString("id")))return item;
        }
        return null;
    }
    int dp(float n){return Math.round(n*a.getResources().getDisplayMetrics().density);}
    GradientDrawable box(int color,int radius) {
        GradientDrawable bg=new GradientDrawable();
        bg.setColor(color);bg.setCornerRadius(dp(radius));return bg;
    }
    void action(View v,Runnable run){
        v.setOnClickListener(x->run.run());
        v.setFocusable(true);
        v.setForeground(new RippleDrawable(ColorStateList.valueOf(0x2110684c),null,box(PANEL,14)));
    }
    LinearLayout stack(){LinearLayout v=new LinearLayout(a);v.setOrientation(LinearLayout.VERTICAL);return v;}
    LinearLayout row(){LinearLayout v=new LinearLayout(a);v.setGravity(Gravity.CENTER_VERTICAL);return v;}
    LinearLayout card(){
        LinearLayout c=stack();pad(c,16,14);
        GradientDrawable bg=box(PANEL,19);bg.setStroke(dp(1),LINE);c.setBackground(bg);return c;
    }
    void pad(View v,int x,int y){v.setPadding(dp(x),dp(y),dp(x),dp(y));}
    void gap(LinearLayout l,int size){l.addView(new Space(a),dp(size),dp(size));}
    void add(LinearLayout l,View v,int top){
        LinearLayout.LayoutParams p=new LinearLayout.LayoutParams(MATCH_PARENT,WRAP_CONTENT);
        p.topMargin=dp(top);l.addView(v,p);
    }
    void flex(LinearLayout row,View v){row.addView(v,new LinearLayout.LayoutParams(0,WRAP_CONTENT,1));}
    TextView text(String s,int size,int color,boolean bold){
        TextView v=new TextView(a);v.setText(s);v.setTextSize(size);v.setTextColor(color);
        v.setIncludeFontPadding(false);v.setLineSpacing(dp(2),1);
        if(bold)v.setTypeface(Typeface.DEFAULT,Typeface.BOLD);
        return v;
    }
    TextView title(String s){return text(s,17,INK,true);}
    TextView note(String s){return text(s,13,SUB,false);}
    TextView pill(String s,boolean active,Runnable run){
        TextView v=text(s,14,active?PANEL:PINE,true);
        pad(v,13,9);v.setMinHeight(dp(40));v.setGravity(Gravity.CENTER);v.setBackground(box(active?PINE:MINT,14));
        if(run!=null)action(v,run);
        return v;
    }
    TextView menu(String s,Runnable run){
        TextView v=text(s,16,INK,false);pad(v,14,14);v.setBackground(box(PAPER,13));action(v,run);return v;
    }
    EditText field(LinearLayout l,String label,String value,String hint,int max,boolean multiline){
        if(!label.isEmpty())add(l,text(label,13,SUB,true),14);
        EditText e=new EditText(a);e.setTextSize(16);e.setTextColor(INK);e.setHintTextColor(0xff748681);
        e.setHint(hint);e.setBackground(box(PAPER,10));pad(e,12,11);
        e.setSingleLine(!multiline);
        if(multiline){e.setMinLines(2);e.setMaxLines(6);e.setGravity(Gravity.TOP|Gravity.START);}
        e.setFilters(new InputFilter[]{new InputFilter.LengthFilter(max)});
        e.setSaveEnabled(false);e.setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_NO);
        e.setText(value);add(l,e,6);return e;
    }
    EditText password(LinearLayout l,String label,String hint,int max){
        EditText e=field(l,label,"",hint,max,false);
        e.setInputType(InputType.TYPE_CLASS_TEXT|InputType.TYPE_TEXT_VARIATION_PASSWORD);
        e.setImeOptions(e.getImeOptions()|android.view.inputmethod.EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING);
        return e;
    }
    CheckBox check(LinearLayout l,String label,boolean enabled){
        CheckBox c=new CheckBox(a);c.setText(label);c.setTextColor(INK);c.setTextSize(15);
        c.setChecked(enabled);c.setMinHeight(dp(44));add(l,c,3);return c;
    }
    AlertDialog sheet(String title,LinearLayout content,String ok,BooleanSupplier submit){
        ScrollView scroll=new ScrollView(a);scroll.setFillViewport(false);scroll.addView(content);pad(content,21,12);
        AlertDialog.Builder builder=new AlertDialog.Builder(a).setTitle(title).setView(scroll)
                .setNegativeButton(ok==null?"关闭":"取消",null);
        if(ok!=null)builder.setPositiveButton(ok,null);
        AlertDialog dialog=builder.create();
        dialog.setOnShowListener(x->{
            if(ok!=null)dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener(v->{
                if(submit.getAsBoolean())dialog.dismiss();
            });
        });
        dialog.show();return dialog;
    }
    void confirm(String title,String message,String ok,Runnable run){
        new AlertDialog.Builder(a).setTitle(title).setMessage(message).setNegativeButton("取消",null)
                .setPositiveButton(ok,(d,w)->run.run()).show();
    }
    View icon(String name,String label,int color,Runnable run){
        View v=new View(a){
            final Paint p=new Paint(Paint.ANTI_ALIAS_FLAG);
            @Override protected void onDraw(Canvas c){
                float side=Math.min(getHeight(),getWidth())*(name.equals("plus")?.54f:.58f);
                c.translate((getWidth()-side)/2,(getHeight()-side)/2);c.scale(side/24,side/24);
                p.setColor(color);p.setStrokeWidth(1.85f);p.setStyle(Paint.Style.STROKE);
                p.setStrokeCap(Paint.Cap.ROUND);p.setStrokeJoin(Paint.Join.ROUND);
                switch(name){
                    case "search":c.drawCircle(10,10,6.8f,p);c.drawLine(15,15,21,21,p);break;
                    case "more":p.setStyle(Paint.Style.FILL);for(int i=5;i<=19;i+=7)c.drawCircle(i,12,1.8f,p);break;
                    case "prev":case "next":
                        if(name.equals("next"))c.rotate(180,12,12);
                        c.drawLines(new float[]{15,5,8,12,8,12,15,19},p);break;
                    case "plus":c.drawLines(new float[]{12,4,12,20,4,12,20,12},p);break;
                    case "today":case "month":
                        c.drawRoundRect(3,4.5f,21,21,3,3,p);c.drawLines(new float[]{7,2,7,7,17,2,17,7,3,10,21,10},p);
                        if(name.equals("today"))c.drawLines(new float[]{8,15,11,18,11,18,16,13},p);
                        else{p.setStyle(Paint.Style.FILL);for(int i=8;i<=16;i+=4)c.drawCircle(i,15,1.15f,p);}break;
                    case "tasks":
                        for(int i=6;i<=18;i+=6){c.drawLine(4,i,5,i,p);c.drawLine(10,i,20,i,p);}break;
                    case "stats":
                        c.drawLine(3,21,21,21,p);p.setStrokeWidth(3);
                        c.drawLines(new float[]{6,16,6,10,12,16,12,4,18,16,18,8},p);break;
                    case "done":p.setStyle(Paint.Style.FILL);c.drawCircle(12,12,9.5f,p);
                        p.setColor(PANEL);c.drawLines(new float[]{7,12,11,16,11,16,17,9},p);break;
                    case "todo":c.drawCircle(12,12,8.8f,p);break;
                    case "ai":
                        Path s=new Path();s.moveTo(10,3);s.quadTo(11,12,19,13);s.quadTo(11,14,10,22);
                        s.quadTo(9,14,1,13);s.quadTo(9,12,10,3);c.drawPath(s,p);
                        c.drawLines(new float[]{19,2,19,8,16,5,22,5},p);break;
                }
            }
        };
        v.setContentDescription(label);if(run!=null)action(v,run);return v;
    }
    void tool(LinearLayout bar,String icon,String label,Runnable click){
        bar.addView(icon(icon,label,PINE,click),dp(43),dp(44));
    }
}
