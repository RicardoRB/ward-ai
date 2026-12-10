protocol Named {}
protocol Ranked {}

protocol Entry: Named & Ranked
where Self: AnyObject {}

protocol Store: Named, Ranked
where Item == Int {
    associatedtype Item
}
