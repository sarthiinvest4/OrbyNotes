class AppStrings {
  final bool isHindi;
  const AppStrings(this.isHindi);

  String get appTitle => 'OrbyNotes';
  String get subtitle => isHindi
      ? 'ऑफलाइन-फर्स्ट निजी ज्ञान और उत्पादकता वॉल्ट'
      : 'Offline-First Private Knowledge & Productivity';

  String get dashboard => isHindi ? 'डैशबोर्ड' : 'Dashboard';
  String get notes => isHindi ? 'नोट्स' : 'Notes';
  String get foldersTags => isHindi ? 'फ़ोल्डर और टैग' : 'Folders & Tags';
  String get search => isHindi ? 'खोज' : 'Search';
  String get voice => isHindi ? 'वॉइस नोट्स' : 'Voice Notes';
  String get tasks => isHindi ? 'कार्य' : 'Tasks';
  String get projects => isHindi ? 'प्रोजेक्ट्स' : 'Projects';
  String get goals => isHindi ? 'लक्ष्य' : 'Goals';
  String get calendar => isHindi ? 'कैलेंडर' : 'Calendar';
  String get study => isHindi ? 'अध्ययन और फ़्लैशकार्ड' : 'Study & Flashcards';
  String get knowledge => isHindi ? 'नॉलेज एक्सप्लोरर' : 'Knowledge Explorer';
  String get finance => isHindi ? 'व्यक्तिगत वित्त' : 'Personal Finance';
  String get vault => isHindi ? 'डिजिटल वॉल्ट' : 'Digital Vault';
  String get syncCenter => isHindi ? 'सेटिंग्स और सिंक' : 'Settings & Sync';

  String get offlineBadge => isHindi
      ? '100% ऑफलाइन • स्थानीय SQLite'
      : '100% Offline • Local SQLite';
  String get welcomeTitle =>
      isHindi ? 'OrbyNotes में आपका स्वागत है' : 'Welcome to OrbyNotes';
  String get quickActions => isHindi ? 'त्वरित कार्य' : 'Quick Actions';
  String get newNote => isHindi ? 'नया नोट' : 'New Note';
  String get newTask => isHindi ? 'नया कार्य' : 'New Task';
  String get addTransaction => isHindi ? 'लेन-देन जोड़ें' : 'Add Transaction';
  String get addVaultDoc => isHindi ? 'दस्तावेज़ जोड़ें' : 'Add Document';

  String get save => isHindi ? 'सहेजें' : 'Save';
  String get cancel => isHindi ? 'रद्द करें' : 'Cancel';
  String get delete => isHindi ? 'हटाएं' : 'Delete';
  String get edit => isHindi ? 'संपादित करें' : 'Edit';
  String get preview => isHindi ? 'पूर्वावलोकन' : 'Preview';
  String get close => isHindi ? 'बंद करें' : 'Close';
  String get confirmDeleteTitle =>
      isHindi ? 'हटाने की पुष्टि करें' : 'Confirm Delete';
  String get confirmDeleteBody => isHindi
      ? 'क्या आप वाकई इस रिकॉर्ड को हटाना चाहते हैं?'
      : 'Are you sure you want to delete this item?';

  String get titleLabel => isHindi ? 'शीर्षक' : 'Title';
  String get folderLabel => isHindi ? 'फ़ोल्डर' : 'Folder';
  String get tagsLabel =>
      isHindi ? 'टैग (कॉमा से अलग)' : 'Tags (comma-separated)';
  String get contentLabel => isHindi ? 'मार्कडाउन सामग्री' : 'Markdown Content';
  String get searchNotesHint =>
      isHindi ? 'शीर्षक, सामग्री या टैग खोजें...' : 'Search title, content, or tags...';
  String get noNotes => isHindi
      ? 'अभी कोई नोट नहीं है। शुरू करने के लिए "नया नोट" दबाएं।'
      : 'No notes yet. Tap "New Note" to create one offline.';
  String get autosaved => isHindi ? 'ऑटो-सेव हो गया' : 'Autosaved';
  String get requiredTitle =>
      isHindi ? 'कृपया शीर्षक दर्ज करें' : 'Title is required';

  String get taskTitleLabel => isHindi ? 'कार्य का नाम' : 'Task Title';
  String get priorityLabel => isHindi ? 'प्राथमिकता' : 'Priority';
  String get projectLabel => isHindi ? 'प्रोजेक्ट' : 'Project';
  String get goalLabel => isHindi ? 'लक्ष्य' : 'Goal';
  String get dueDateLabel => isHindi ? 'नियत तिथि' : 'Due Date';
  String get noTasks => isHindi
      ? 'कोई कार्य नहीं मिला।'
      : 'No tasks found. Add one to track offline.';

  String get addFlashcard => isHindi ? 'फ़्लैशकार्ड जोड़ें' : 'Add Flashcard';
  String get frontLabel => isHindi ? 'प्रश्न / सामने' : 'Front (Question)';
  String get backLabel => isHindi ? 'उत्तर / पीछे' : 'Back (Answer)';
  String get subjectLabel => isHindi ? 'विषय' : 'Subject';
  String get startReview => isHindi ? 'समीक्षा शुरू करें' : 'Review Due Cards';
  String get startQuiz => isHindi ? 'क्विज़ मोड' : 'Quiz Mode';
  String get noFlashcards => isHindi
      ? 'अभी कोई फ़्लैशकार्ड नहीं है। अभ्यास शुरू करने के लिए कार्ड जोड़ें।'
      : 'No flashcards yet. Add cards to review and quiz offline.';

  String get knowledgeHint => isHindi
      ? 'नोट्स में [[लिंक]] या #टैग के बीच संबंध देखें'
      : 'Explore [[wikilinks]] and #tags across your local notes';
  String get noKnowledge => isHindi
      ? 'अभी कोई [[लिंक]] या #टैग नहीं मिला। किसी नोट में [[विषय]] जोड़ें।'
      : 'No [[wikilinks]] or #tags found yet. Add [[Topic]] inside any note.';

  String get voiceUnavailableTitle =>
      isHindi ? 'Android RC1 में उपलब्ध नहीं' : 'Desktop-Only in RC1';
  String get voiceUnavailableBody => isHindi
      ? 'ऑफ़लाइन Whisper वॉइस ट्रांसक्रिप्शन केवल Windows Desktop ऐप में उपलब्ध है। Android RC1 में फ़ेक रिकॉर्डिंग या ट्रांसक्रिप्शन शामिल नहीं है।'
      : 'Offline Whisper voice transcription runs on Windows Desktop. Android RC1 does not include on-device audio transcription.';

  String get income => isHindi ? 'आय' : 'Income';
  String get expense => isHindi ? 'खर्च' : 'Expense';
  String get transfer => isHindi ? 'ट्रांसफ़र' : 'Transfer';
  String get netBalance => isHindi ? 'शुद्ध शेष' : 'Net Balance';
  String get amountInr => isHindi ? 'राशि (INR)' : 'Amount (INR)';
  String get categoryLabel => isHindi ? 'श्रेणी' : 'Category';
  String get accountLabel => isHindi ? 'खाता' : 'Account';
  String get invalidAmount =>
      isHindi ? 'सही सकारात्मक राशि दर्ज करें' : 'Enter a valid positive amount';
  String get noTransactions =>
      isHindi ? 'अभी कोई लेन-देन नहीं है।' : 'No transactions logged yet.';

  String get docTitleLabel => isHindi ? 'दस्तावेज़ का नाम' : 'Document Title';
  String get sensitiveIdLabel => isHindi
      ? 'संवेदनशील नंबर (स्वतः मास्क होगा)'
      : 'Sensitive Reference (masked automatically)';
  String get expiryDateLabel =>
      isHindi ? 'समाप्ति तिथि (वैकल्पिक)' : 'Expiry Date (optional)';
  String get vaultNotesLabel => isHindi ? 'टिप्पणी' : 'Notes';
  String get vaultSearchHint =>
      isHindi ? 'दस्तावेज़ खोजें...' : 'Search vault documents...';
  String get vaultPrivacyNote => isHindi
      ? 'मेटाडेटा केवल डिवाइस के निजी स्टोरेज में सहेजा जाता है (Android क्लाउड बैकअप बंद है)। संवेदनशील आईडी मास्क की जाती है।'
      : 'Metadata is stored in app-private storage (Android cloud backup disabled). Reference IDs are masked before saving; SQLite is not SQLCipher-encrypted in RC1.';
  String get noVaultDocs =>
      isHindi ? 'अभी कोई दस्तावेज़ नहीं है।' : 'No vault documents stored yet.';

  String get appearanceSection => isHindi ? 'थीम और भाषा' : 'Appearance & Language';
  String get themeLabel => isHindi ? 'थीम' : 'Theme';
  String get languageLabel => isHindi ? 'भाषा' : 'Language';
  String get storageSection => isHindi ? 'स्थानीय स्टोरेज और बैकअप' : 'Local Storage & Backup';
  String get verifyIntegrity =>
      isHindi ? 'डेटाबेस जांचें' : 'Run DB Integrity Check';
  String get exportBackup =>
      isHindi ? 'स्थानीय JSON बैकअप निर्यात करें' : 'Export Local JSON Backup';
  String get syncSection =>
      isHindi ? 'वैकल्पिक सेल्फ़-होस्टेड E2EE सिंक' : 'Optional Self-Hosted E2EE Sync';
  String get syncLocalOnlyLabel => isHindi
      ? 'सिंक कॉन्फ़िगर नहीं है — स्थानीय-केवल मोड सक्रिय'
      : 'Sync Not Configured — Running in Local-Only Mode';
}
