const t = {
  home: ['Home', 'الرئيسية'], accounts: ['Accounts', 'الحسابات'], add: ['Add account', 'إضافة حساب'], settings: ['Settings', 'الإعدادات'],
  lock: ['Lock', 'قفل'], unlock: ['Unlock', 'فتح القفل'], master: ['Master password', 'كلمة المرور الرئيسية'],
  preview: ['Your vault is encrypted on this PC.', 'خزنتك مشفّرة على هذا الجهاز.'],
  search: ['Search accounts', 'ابحث في الحسابات'], favorites: ['Favorites', 'المفضلة'], recent: ['Recent', 'الأخيرة'],
  categories: ['Categories', 'الفئات'], companies: ['Companies', 'الشركات'], all: ['All', 'الكل'],
  work: ['Work', 'العمل'], personal: ['Personal', 'شخصي'], finance: ['Finance', 'المالية'], social: ['Social', 'اجتماعي'],
  company: ['Company or platform', 'الشركة أو المنصة'], name: ['Account name', 'اسم الحساب'], user: ['Username or email', 'اسم المستخدم أو البريد'],
  password: ['Password', 'كلمة المرور'], number: ['Account number', 'رقم الحساب'], category: ['Category', 'الفئة'], notes: ['Notes', 'ملاحظات'],
  save: ['Save account', 'حفظ الحساب'], added: ['Account added', 'تمت إضافة الحساب'],
  session: ['Saved on this PC. Passwords and notes are encrypted; names and usernames are not.', 'يُحفظ على هذا الجهاز. كلمات المرور والملاحظات مشفّرة، أما الأسماء وأسماء المستخدمين فلا.'],
  copy: ['Copy', 'نسخ'], copied: ['Copied', 'تم النسخ'], copyFail: ['Copy failed', 'تعذر النسخ'], show: ['Show', 'إظهار'], hide: ['Hide', 'إخفاء'],
  favorite: ['Favorite', 'المفضلة'], empty: ['No accounts found. Try another search or filter.', 'لا توجد حسابات. جرّب بحثًا أو تصفية أخرى.'],
  theme: ['Theme', 'المظهر'], glass: ['Glass', 'زجاجي'], dark: ['Dark', 'داكن'], light: ['Light', 'فاتح'], language: ['Language', 'اللغة'],
  reduce: ['Reduced effects', 'تقليل المؤثرات'], compact: ['Compact lists', 'قوائم مضغوطة'],
  clear: ['Clear search and filters', 'مسح البحث والتصفية'], noFav: ['Star an account to see it here.', 'ميّز حسابًا بنجمة ليظهر هنا.'],
  lockAsk: ['Lock PASS?', 'قفل PASS؟'], lockBody: ['Your accounts stay saved. You will need the master password to open them.', 'تبقى حساباتك محفوظة. ستحتاج إلى كلمة المرور الرئيسية لفتحها.'], cancel: ['Cancel', 'إلغاء'],
  minimize: ['Minimize', 'تصغير'], maximize: ['Maximize', 'تكبير'], close: ['Close', 'إغلاق'],
  required: ['This field is required.', 'هذا الحقل مطلوب.'], collapse: ['Collapse sidebar', 'طي الشريط الجانبي'], open: ['Open', 'فتح'], copyUser: ['Copy username', 'نسخ اسم المستخدم'], copyPass: ['Copy password', 'نسخ كلمة المرور'],
  newMaster: ['Create a master password', 'أنشئ كلمة مرور رئيسية'], confirmMaster: ['Repeat the master password', 'أعد كتابة كلمة المرور الرئيسية'], createVault: ['Create vault', 'إنشاء الخزنة'],
  masterHint: ['At least 8 characters. It cannot be recovered if you forget it.', '8 أحرف على الأقل. لا يمكن استعادتها إذا نسيتها.'],
  edit: ['Edit', 'تعديل'], editAccount: ['Edit account', 'تعديل الحساب'], saved: ['Changes saved', 'تم حفظ التغييرات'], delete: ['Delete', 'حذف'], confirmDelete: ['Yes, delete it', 'نعم، احذفه'],
  autoLock: ['Auto-lock (minutes)', 'القفل التلقائي (بالدقائق)'], never: ['Never', 'أبدًا'], autoBackup: ['Automatic backups', 'النسخ الاحتياطي التلقائي'], backups: ['Backups', 'النسخ الاحتياطية'],
  backupNow: ['Back up now', 'انسخ الآن'], backupDone: ['Backup created', 'تم إنشاء النسخة'], backupPass: ['Master password for this backup', 'كلمة المرور الرئيسية لهذه النسخة'],
  restore: ['Restore backup', 'استعادة النسخة'], restoreWarn: ['Restoring replaces every saved account.', 'الاستعادة تستبدل جميع الحسابات المحفوظة.'], restored: ['Backup restored', 'تمت استعادة النسخة'], about: ['About', 'حول'],
} satisfies Record<string, [string, string]>;
export type Key = keyof typeof t;
export type Lang = 'en' | 'ar';
export const translate = (lang: Lang) => (k: Key) => t[k][lang === 'en' ? 0 : 1];
