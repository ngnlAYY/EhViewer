package com.hippo.ehviewer.bridge.gallery;
import java.nio.file.*;
import java.util.*;

class GalleryActionsBridgeKt {
    private static native int[] nativeGalleryActionsV1(int operation,int[] facts);
    private static native int nativeCommentAnchorV1(char[] url,byte[] digits,long[] ids);
    private static boolean kotlinWhitespace(char c){return Character.isWhitespace(c)||Character.isSpaceChar(c);}
    private static String trim(String s){int a=0,b=s.length();while(a<b&&kotlinWhitespace(s.charAt(a)))a++;while(b>a&&kotlinWhitespace(s.charAt(b-1)))b--;return s.substring(a,b);}
    private static List<String> rows(String status){
        List<String> result=new ArrayList<>();
        for(String part:status.split(",",-1)){
            String str=trim(part);int index=str.lastIndexOf(' ');
            if(index<0){result.add(str);result.add("");}
            else{result.add(trim(str.substring(0,index)));result.add(trim(str.substring(index+1)));}
        }
        return result;
    }
    private static int[] frame(String text,int... prefix){
        int[] ws=text.chars().filter(c->kotlinWhitespace((char)c)).distinct().toArray();
        int[] result=Arrays.copyOf(prefix,prefix.length+1+text.length()+ws.length);
        result[prefix.length]=text.length();
        for(int i=0;i<text.length();i++)result[prefix.length+1+i]=text.charAt(i);
        System.arraycopy(ws,0,result,prefix.length+1+text.length(),ws.length);
        return result;
    }
    private static int anchor(String url,long[] ids){
        byte[] digits=new byte[url.length()];
        for(int i=0;i<url.length();i++){int d=Character.digit(url.charAt(i),10);digits[i]=(byte)((d<0?15:d)|(Character.isDigit(url.charAt(i))?16:0));}
        return nativeCommentAnchorV1(url.toCharArray(),digits,ids);
    }
    public static void main(String[] args) {
        System.load(Path.of(args[0]).toAbsolutePath().toString());
        for(int mask=0;mask<128;mask++){
            boolean[] f=new boolean[7];int[] facts=new int[7];
            for(int i=0;i<7;i++){f[i]=(mask>>i&1)==1;facts[i]=f[i]?1:0;}
            List<Integer> expected=new ArrayList<>(List.of(0));
            if(!f[0]&&!f[1])expected.add(1);
            if(f[1])expected.add(2);
            if(f[2])expected.add(f[3]?4:3);
            if(f[4])expected.add(f[5]?6:5);
            if(f[6])expected.add(7);
            if(!Arrays.equals(expected.stream().mapToInt(Integer::intValue).toArray(),nativeGalleryActionsV1(0,facts)))throw new AssertionError("Comment menu mismatch "+mask);
        }
        if(nativeGalleryActionsV1(1,new int[]{1})[0]!=1||nativeGalleryActionsV1(1,new int[]{0})[0]!=-1)throw new AssertionError("Vote value");
        for(int up=0;up<=1;up++)for(int vote:new int[]{-1,0,1,Integer.MIN_VALUE}){
            int expected=up==1?(vote!=0?0:1):(vote!=0?2:3);
            if(nativeGalleryActionsV1(2,new int[]{up,vote})[0]!=expected)throw new AssertionError("Vote message");
        }
        for(String status:new String[]{"","alice +1, bob -1","a +1,b,"," , ,","  x   y   +2  ,\tz\t","\u3000n\u3000+1\u3000","a\u00a0+1","\ud800 \udc00,\udbff"}){
            int[] ranges=nativeGalleryActionsV1(4,frame(status));
            List<String> actual=new ArrayList<>();
            for(int i=0;i<ranges.length;i+=2)actual.add(status.substring(ranges[i],ranges[i+1]));
            if(!actual.equals(rows(status)))throw new AssertionError("Vote status mismatch: "+status);
        }
        String tag="female:big:x",translation="big:x";
        int[] tagFrame=new int[3+tag.length()+translation.length()];
        tagFrame[0]=1;tagFrame[1]=0;tagFrame[2]=tag.length();
        for(int i=0;i<tag.length();i++)tagFrame[3+i]=tag.charAt(i);
        for(int i=0;i<translation.length();i++)tagFrame[3+tag.length()+i]=translation.charAt(i);
        if(!Arrays.equals(new int[]{7,0,0,1,0,3,0,4,0,5,1,6,-1},nativeGalleryActionsV1(3,tagFrame)))throw new AssertionError("Tag menu");
        long[] ids={7,42,-5,5,42,Long.MAX_VALUE,Long.MIN_VALUE,1};
        for(String url:new String[]{"#c42","#c+5","#c-5","#c0042","#c9223372036854775807","#c-9223372036854775808","#c9223372036854775808","#c\u0661","#c\uff15","#c","#c+","#c-","#c 1","#cx","#c8","#C42"," #c42","x"}){
            int expected;
            if(!url.startsWith("#c"))expected=-2;
            else{
                Long id;try{id=Long.parseLong(url.substring(2));}catch(NumberFormatException e){id=null;}
                expected=-1;
                if(id!=null)for(int i=0;i<ids.length;i++)if(ids[i]==id){expected=i;break;}
            }
            if(anchor(url,ids)!=expected)throw new AssertionError("Anchor mismatch "+url);
        }
        Object[][] bad={{0,null},{0,new int[]{0,0,0,0,0,0,2}},{3,new int[]{0,0,3,65}},{3,new int[]{0,3,0}},{4,new int[]{1,65,-1}},{4,new int[1048577]},{9,new int[0]}};
        for(Object[] item:bad){
            try{nativeGalleryActionsV1((Integer)item[0],(int[])item[1]);throw new AssertionError("Invalid frame accepted");}catch(RuntimeException expected){}
        }
        try{nativeCommentAnchorV1(new char[]{'#','c','1'},new byte[]{15,15},new long[0]);throw new AssertionError("Mismatched digits accepted");}catch(RuntimeException expected){}
        System.out.println("Gallery actions JNI: menus, vote feedback, vote-status rows, tag menu and toLongOrNull anchors passed");
    }
}
