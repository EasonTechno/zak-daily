package com.zakdaily.app;

import android.Manifest;
import android.app.Activity;
import android.app.AlertDialog;
import android.content.*;
import android.content.pm.PackageManager;
import android.graphics.Insets;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.provider.Settings;
import android.util.AtomicFile;
import android.view.*;
import android.widget.*;
import android.window.OnBackInvokedDispatcher;

import org.json.*;
import java.io.*;
import java.nio.charset.StandardCharsets;
import java.time.*;
import java.util.UUID;
import java.util.concurrent.*;
import java.util.function.Consumer;

import static com.zakdaily.app.Ui.*;

/** The only JNI boundary is a UTF-8 JSON command and its response. */
public final class MainActivity extends Activity {
    static { System.loadLibrary("zak_core"); }
    private static native byte[] call(byte[] request);
    private static final int SAVE=61, OPEN=62, NOTIFY=63;
    private final ExecutorService io=Executors.newSingleThreadExecutor();
    private AtomicFile file;
    private String device, pendingExport;
    private boolean saving;
    private FrameLayout root;
    JSONObject state;
    LocalDate selected=LocalDate.now();
    private LocalDate lastDay=selected;
    Schedule schedule;
    Services services;
    AutoSync automatic;
    boolean available(){return alive()&&state!=null&&!saving&&hasWindowFocus();}
    private boolean alive(){return !isFinishing()&&!isDestroyed();}

    @Override @SuppressWarnings("deprecation")
    protected void onCreate(Bundle saved){
        super.onCreate(saved);
        root=new FrameLayout(this);root.setBackgroundColor(PAPER);
        root.addView(new ProgressBar(this),new FrameLayout.LayoutParams(-2,-2,Gravity.CENTER));
        if(Build.VERSION.SDK_INT==26)getWindow().getDecorView().setSystemUiVisibility(
                View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR|View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR);
        if(Build.VERSION.SDK_INT>=30){
            if(Build.VERSION.SDK_INT<35)getWindow().setDecorFitsSystemWindows(false);
            root.setOnApplyWindowInsetsListener((view,insets)->{
                Insets r=insets.getInsets(WindowInsets.Type.systemBars()|WindowInsets.Type.displayCutout()|WindowInsets.Type.ime());
                view.setPadding(r.left,r.top,r.right,r.bottom);return WindowInsets.CONSUMED;
            });
        }
        setContentView(root);
        if(Build.VERSION.SDK_INT>=33)getOnBackInvokedDispatcher().registerOnBackInvokedCallback(
                OnBackInvokedDispatcher.PRIORITY_DEFAULT,this::back);
        file=new AtomicFile(new File(getFilesDir(),"zak-native.json"));
        SharedPreferences prefs=getSharedPreferences("native",MODE_PRIVATE);
        device=prefs.getString("device",null);
        if(device==null){device=UUID.randomUUID().toString();prefs.edit().putString("device",device).apply();}
        schedule=new Schedule(this);
        automatic=new AutoSync(this);
        services=new Services(this);
        load();
    }

    private void load(){
        io.execute(()->{
            try{
                JSONObject old=null;
                try{old=new JSONObject(new String(file.readFully(),StandardCharsets.UTF_8));}
                catch(FileNotFoundException absent){
                    if(file.getBaseFile().exists())throw absent;
                }
                JSONObject reply=invoke(old==null?"new":"read",old==null?obj():old,obj());
                JSONObject next=reply.getJSONObject("state");
                if(old==null)writeState(next);
                ui(()->{state=next;render();reschedule();openReminder(getIntent());});
            }catch(Exception | StackOverflowError invalid){
                ui(()->new AlertDialog.Builder(this).setTitle("暂时无法读取本机日程")
                        .setMessage("原文件已保留。请检查可用空间或稍后重试。")
                        .setCancelable(false).setNegativeButton("退出",(d,w)->finish())
                        .setPositiveButton("重试",(d,w)->load()).show());
            }
        });
    }
    void ui(Runnable run){runOnUiThread(()->{if(alive())run.run();});}
    void message(String text){Toast.makeText(this,text,Toast.LENGTH_LONG).show();}
    void render(){
        if(state==null)return;
        View content=schedule.render();root.removeAllViews();root.addView(content);
    }
    private JSONObject invoke(String op,JSONObject base,JSONObject args) throws JSONException {
        set(args,"op",op,"state",base,"device",device,"today",LocalDate.now().toString());
        byte[] result=call(args.toString().getBytes(StandardCharsets.UTF_8));
        if(result==null)throw new JSONException("core");
        return new JSONObject(new String(result,StandardCharsets.UTF_8));
    }
    void request(String op,JSONObject args,Consumer<JSONObject> done){
        requestFrom(state,op,args,done);
    }
    void requestFrom(JSONObject base,String op,JSONObject args,Consumer<JSONObject> done){
        io.execute(()->{
            try{
                JSONObject reply=invoke(op,base,args);
                ui(()->done.accept(reply));
            }catch(Exception | StackOverflowError invalid){
                ui(()->done.accept(obj("ok",false,"error","无法读取处理结果，请检查数据格式。")));
            }
        });
    }
    boolean checked(JSONObject reply){
        if(reply.optBoolean("ok"))return true;
        message(reply.optString("error","操作失败，请重试。"));return false;
    }
    void change(String op,Object... args){
        if(saving){message("正在保存，请稍候");return;}
        JSONObject base=state;
        saving=true;
        request(op,obj(args),reply->{
            saving=false;
            if(checked(reply))install(base,reply.optJSONObject("state"),null);
        });
    }
    private void writeState(JSONObject next)throws IOException{
        FileOutputStream out=file.startWrite();
        try{
            out.write(next.toString().getBytes(StandardCharsets.UTF_8));
            file.finishWrite(out);
        }catch(IOException | RuntimeException error){file.failWrite(out);throw error;}
    }
    // Publish a new immutable snapshot only after a successful private atomic save.
    void install(JSONObject expected,JSONObject next,Runnable after){
        if(expected!=state||saving){message("本机日程已变化，请重新尝试。");return;}
        if(next==null||next.optJSONArray("tasks")==null){message("日程内容不完整，未写入。");return;}
        saving=true;
        io.execute(()->{
            try{
                writeState(next);
                ui(()->{state=next;saving=false;render();reschedule();if(after!=null)after.run();});
            }catch(IOException | RuntimeException failure){
                ui(()->{saving=false;message("保存失败，请检查可用空间。");});
            }
        });
    }
    void replace(JSONObject next){change("replace","next",next);}
    void requestNotifications(){
        if(ReminderReceiver.allowed(this))return;
        if(Build.VERSION.SDK_INT>=33&&checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS)!=PackageManager.PERMISSION_GRANTED){
            requestPermissions(new String[]{Manifest.permission.POST_NOTIFICATIONS},NOTIFY);
        }else notificationSettings();
    }
    void notificationSettings(){
        try{startActivity(new Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
                .putExtra(Settings.EXTRA_APP_PACKAGE,getPackageName()));}
        catch(ActivityNotFoundException unavailable){message("请在系统设置中允许通知。");}
    }
    void reschedule(){
        if(state==null)return;
        JSONArray queue=new JSONArray(),todo=rows(state,"tasks");
        for(int i=0;i<todo.length();i++){
            JSONObject t=todo.optJSONObject(i);
            if(t==null||!t.optBoolean("remind")||t.optBoolean("done")||t.optBoolean("inbox"))continue;
            try{
                long at=LocalDateTime.parse(t.optString("date")+"T"+t.optString("time"))
                        .minusMinutes(t.optInt("lead",0)).atZone(ZoneId.systemDefault()).toInstant().toEpochMilli();
                queue.put(obj("id",t.optString("id"),"title",t.optString("title"),"at",at));
            }catch(DateTimeException ignored){}
        }
        ReminderReceiver.update(this,queue.toString());
    }
    @Override protected void onResume(){
        super.onResume();
        LocalDate today=LocalDate.now();
        if(!lastDay.equals(today)){
            if(selected.equals(lastDay))selected=today;
            lastDay=today;render();
        }
        reschedule();automatic.foreground(true);
    }
    @Override protected void onPause(){automatic.foreground(false);super.onPause();}
    @Override public void onRequestPermissionsResult(int code,String[] permissions,int[] results){
        super.onRequestPermissionsResult(code,permissions,results);
        if(code==NOTIFY){
            if(!ReminderReceiver.allowed(this))message("通知尚未开启，可在系统设置中允许通知。");
            reschedule();
        }
    }
    void saveBackup(String name,String data){
        pendingExport=data;
        picker(new Intent(Intent.ACTION_CREATE_DOCUMENT).setType("application/json")
                .putExtra(Intent.EXTRA_TITLE,name),SAVE);
    }
    void chooseBackup(){
        picker(new Intent(Intent.ACTION_OPEN_DOCUMENT).setType("*/*")
                .putExtra(Intent.EXTRA_MIME_TYPES,new String[]{"application/json","text/plain","application/octet-stream"}),OPEN);
    }
    private void picker(Intent intent,int code){
        try{startActivityForResult(intent.addCategory(Intent.CATEGORY_OPENABLE),code);}
        catch(ActivityNotFoundException|SecurityException e){pendingExport=null;message("无法打开系统文件选择器");}
    }
    @Override protected void onActivityResult(int request,int result,Intent data){
        super.onActivityResult(request,result,data);
        Uri uri=result==RESULT_OK&&data!=null?data.getData():null;
        String pending=pendingExport;pendingExport=null;
        if(uri==null||!"content".equals(uri.getScheme()))return;
        io.execute(()->{
            try{
                if(request==SAVE&&pending!=null){
                    try(OutputStream out=getContentResolver().openOutputStream(uri,"wt")){
                        if(out==null)throw new IOException();
                        out.write(pending.getBytes(StandardCharsets.UTF_8));
                    }
                    ui(()->message("文件已保存"));
                }else if(request==OPEN){
                    try(InputStream in=getContentResolver().openInputStream(uri)){
                        if(in==null)throw new IOException();
                        ByteArrayOutputStream bytes=new ByteArrayOutputStream();
                        byte[] block=new byte[8192];int count;
                        while((count=in.read(block))!=-1){
                            if(bytes.size()+count>16*1024*1024)throw new IOException();
                            bytes.write(block,0,count);
                        }
                        JSONObject input=new JSONObject(bytes.toString("UTF-8"));
                        ui(()->services.importFile(input));
                    }
                }
            }catch(Exception | StackOverflowError invalid){ui(()->message("文件操作失败。请选择有效的 JSON 备份，最大 16 MiB。"));}
        });
    }
    @Override protected void onNewIntent(Intent intent){super.onNewIntent(intent);setIntent(intent);openReminder(intent);}
    private void openReminder(Intent intent){
        if(state==null||intent==null)return;
        String id=intent.getStringExtra("task");
        if(id==null)return;
        intent.removeExtra("task");
        JSONObject item=find(state,"tasks",id);
        if(item!=null)schedule.edit(item);
    }
    private void back(){if(state==null||!schedule.back())moveTaskToBack(true);}
    @Override @SuppressWarnings("deprecation") public void onBackPressed(){back();}
    @Override protected void onDestroy(){
        automatic.close();services.close();io.shutdown();super.onDestroy();
    }
}
