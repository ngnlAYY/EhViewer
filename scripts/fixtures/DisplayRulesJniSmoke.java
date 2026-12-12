package com.hippo.ehviewer.bridge;
import java.nio.file.*;
import java.util.*;

class DisplayRulesBridgeKt {
    private static native int[] nativeDisplayRulesV1(int operation,int[] facts);
    private static int bucket(float rating){int r=Math.round(rating*2f);return r>=1&&r<=10?r:0;}
    private static int[] archives(Object[][] items){
        List<Integer> facts=new ArrayList<>(List.of(items.length));
        for(Object[] item:items){
            facts.add((Boolean)item[0]?1:0);
            for(int f=1;f<=2;f++){String s=(String)item[f];facts.add(s.length());s.chars().forEach(facts::add);}
        }
        return facts.stream().mapToInt(Integer::intValue).toArray();
    }
    public static void main(String[] args) {
        System.load(Path.of(args[0]).toAbsolutePath().toString());
        Random random=new Random(11);
        List<Float> ratings=new ArrayList<>(List.of(0f,-0f,0.24f,0.25f,0.49999997f,0.5f,0.75f,4.74f,4.75f,5f,5.25f,-1f,Float.MAX_VALUE,Float.MIN_VALUE,Float.POSITIVE_INFINITY,Float.NEGATIVE_INFINITY,1.0737418E9f,-1.0737418E9f));
        for(float r=-6f;r<=6f;r+=0.125f){ratings.add(r);ratings.add(Math.nextUp(r));ratings.add(Math.nextDown(r));}
        for(int i=0;i<20000;i++){float r=Float.intBitsToFloat(random.nextInt());if(!Float.isNaN(r))ratings.add(r);}
        for(float rating:ratings){
            int bits=Float.floatToRawIntBits(rating);
            if(nativeDisplayRulesV1(0,new int[]{bits})[0]!=bucket(rating))throw new AssertionError("Rating bucket mismatch "+rating);
            int floor=Float.floatToRawIntBits(rating<.5f?.5f:rating);
            if(nativeDisplayRulesV1(1,new int[]{bits})[0]!=floor)throw new AssertionError("Rating floor mismatch "+rating);
        }
        if(nativeDisplayRulesV1(1,new int[]{0x7fc00001})[0]!=0x7fc00001)throw new AssertionError("NaN floor bits");
        try{nativeDisplayRulesV1(0,new int[]{0x7fc00000});throw new AssertionError("NaN rounded");}
        catch(IllegalArgumentException expected){if(!"Cannot round NaN value.".equals(expected.getMessage()))throw new AssertionError("NaN message");}
        Object[][] items={{true,"org","Free"},{false,"res","Free!"},{true,"1280","Free!"},{false,"org","Free"},{false,"","1,234 GP"}};
        if(!Arrays.equals(new int[]{3,1,1,0,3,0,1,4,1,1,0,0,0,2,2,1},nativeDisplayRulesV1(2,archives(items))))throw new AssertionError("Archive plan");
        for(int field:new int[]{0,1,2,4})for(int order=0;order<=1;order++)for(int group=0;group<=1;group++){
            int flag=group<<4|field<<1|order;
            if(nativeDisplayRulesV1(3,new int[]{field,order,group})[0]!=flag)throw new AssertionError("Sort encode");
        }
        if(nativeDisplayRulesV1(3,new int[]{2,1,0})[0]!=5)throw new AssertionError("Default sort flag must stay 5");
        for(int flag=-300;flag<=300;flag++){
            int fieldValue=(flag&0xF)>>1;
            int[] expected={fieldValue==0||fieldValue==1||fieldValue==2||fieldValue==4?fieldValue:2,flag&1,(flag>>4)==1?1:0};
            if(!Arrays.equals(expected,nativeDisplayRulesV1(4,new int[]{flag})))throw new AssertionError("Sort decode "+flag);
        }
        Object[][] bad={{2,null},{3,new int[]{3,0,0}},{2,new int[]{1,0}},{2,new int[]{1,0,0,0,7}},{2,new int[1048577]},{9,new int[]{0}}};
        for(Object[] item:bad){
            try{nativeDisplayRulesV1((Integer)item[0],(int[])item[1]);throw new AssertionError("Invalid frame accepted");}catch(RuntimeException expected){}
        }
        System.out.println("Display rules JNI: Math.round buckets, rating floor bits, archive labels and sort flags passed");
    }
}
